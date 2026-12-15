import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { CodeLanguage } from "../client/highlight.ts";
import type { FileEditor, Language } from "../client/load.ts";
import type { PlaygroundText } from "../client/messages.ts";
import { useHydrated, usePageHide } from "./hooks.ts";
import { Files, type Figures } from "./playground/Files.tsx";
import { Output } from "./playground/Output.tsx";
import { sizeLimit, useRunner } from "./playground/runner.ts";

// Load fetches the editors and Recite's module, which is large; a slow connection gets a minute.
const loadDeadline = 60_000;

export interface ProjectFile {
  name: string;
  /** The language server's ID for the file's language. */
  language: CodeLanguage;
  text: string;
}

/** A small Recite project the reader can open. */
export interface Example {
  /** Its folder's name, which the page's address can ask for. */
  id: string;
  title: string;
  /** What the scene's text values read as until the reader changes them. */
  values: Record<string, string>;
  /** The scene, then its schema. */
  files: [ProjectFile, ProjectFile];
}

interface Props extends Figures {
  /** The lead first: it opens without script. */
  examples: Example[];
  text: PlaygroundText;
  /** What to say without script. */
  children?: ComponentChildren;
}

/** Nothing downloads until the visitor asks: the files read as code blocks until then. */
type Stage = "reading" | "loading" | "editing";

type Recite = typeof import("../client/load.ts");

type LanguageState =
  | { kind: "idle" }
  | { kind: "starting" }
  | { kind: "connected"; language: Language }
  | { kind: "failed" };

function withDeadline<T>(work: Promise<T>): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error("Recite took too long to load.")), loadDeadline);
  });
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}

/**
 * Small Recite projects, a scene and its schema each, in code editors driven by Recite's language
 * server, and run by its real compiler and runtime. Until the visitor loads Recite, and without
 * script, every file reads as a code block.
 */
export default function Playground({ examples, text, children, ...figures }: Props) {
  const hydrated = useHydrated();
  const [shown, setShown] = useState(0);
  const [selected, setSelected] = useState(0);
  const runner = useRunner(text, text.unloaded, examples[0]!.values);
  // The text values the reader gave each example they've left; its editors keep its edits.
  const values = useRef(new Map<number, Record<string, string>>());
  const showing = useRef(0);
  const recite = useRef<Recite | undefined>(undefined);
  const [languageFailed, setLanguageFailed] = useState(false);
  const [stage, setStage] = useState<Stage>("reading");
  const language = useRef<LanguageState>({ kind: "idle" });
  const compiled = useRef<WebAssembly.Module | undefined>(undefined);
  // Fences a load the visitor gave up on, by its deadline, from a late success.
  const loads = useRef(0);
  const editors = useRef(new Map<number, FileEditor[]>());
  const hosts = useRef<HTMLDivElement[][]>([]);
  const run = useRef<HTMLButtonElement>(null);

  const files = examples[shown]!.files;

  /** The editors for an example, made the first time it's shown after Load. */
  function editorsFor(index: number) {
    const made = editors.current.get(index);
    if (made || !recite.current) return made ?? [];
    const created = examples[index]!.files.map(({ name, language: id, text: contents }, file) =>
      recite.current!.createEditor({
        parent: hosts.current[index]![file]!,
        text: contents,
        label: name,
        language: id,
        onChange: changed,
      }),
    );
    editors.current.set(index, created);
    return created;
  }

  /** The address the language server knows a project file by. */
  const fileUri = ({ projectRoot }: Recite, name: string) => `${projectRoot}${name}`;

  // The language server sees one project at a time: the example on show.
  function connect(index: number) {
    if (language.current.kind !== "connected" || !recite.current) return;
    const { client } = language.current.language;
    const loaded = recite.current;
    editorsFor(index).forEach((editor, file) =>
      editor.connect(client, fileUri(loaded, examples[index]!.files[file]!.name)),
    );
  }

  // Editing and running carry on without the language server; only its checks go.
  function languageLost() {
    language.current = { kind: "failed" };
    for (const made of editors.current.values()) for (const editor of made) editor.disconnect();
    setLanguageFailed(true);
  }

  /** Open an example, keeping the last one's edits and values for when the reader comes back. */
  function show(index: number) {
    const previous = showing.current;
    if (index === previous) return;
    values.current.set(previous, runner.values);
    showing.current = index;
    setShown(index);
    runner.open(
      stage === "editing" ? text.ready : text.unloaded,
      values.current.get(index) ?? examples[index]!.values,
    );
    if (stage !== "editing") return;
    for (const editor of editors.current.get(previous) ?? []) editor.disconnect();
    editorsFor(index);
    connect(index);
  }

  function pick(index: number) {
    show(index);
    // The address names the reader's choice, so a reload or a shared link opens it again.
    const address = new URL(location.href);
    address.searchParams.set("example", examples[index]!.id);
    history.replaceState(history.state, "", address);
  }

  async function startLanguage(loaded: Recite, module: WebAssembly.Module) {
    if (language.current.kind !== "idle") return;
    language.current = { kind: "starting" };
    try {
      // Every example's schema has the same name, so the server keeps the one it started with.
      const started = await loaded.startLanguage(
        module,
        examples[showing.current]!.files[1].name,
        (uri) => {
          const index = showing.current;
          const file = examples[index]!.files.findIndex(
            ({ name }) => uri === fileUri(loaded, name),
          );
          if (file < 0) return null;
          setSelected(file);
          return editorsFor(index)[file]?.view ?? null;
        },
        languageLost,
      );
      language.current = { kind: "connected", language: started };
      connect(showing.current);
    } catch {
      languageLost();
    }
  }

  async function load() {
    const attempt = ++loads.current;
    setStage("loading");
    runner.setStatus(text.loadingRecite);
    try {
      const loaded = await withDeadline(import("../client/load.ts"));
      const module = await withDeadline(loaded.reciteModule());
      if (attempt !== loads.current) return;
      compiled.current = module;
      recite.current = loaded;
      editorsFor(showing.current);
      setStage("editing");
      runner.setStatus(text.ready);
      void startLanguage(loaded, module);
    } catch {
      if (attempt !== loads.current) return;
      loads.current += 1;
      setStage("reading");
      runner.setStatus(text.loadFailed);
    }
  }

  function runScene() {
    const [scene, schema] = editorsFor(showing.current).map(({ view }) =>
      view.state.doc.toString(),
    );
    const module = compiled.current;
    if (scene === undefined || schema === undefined || !module) return;
    runner.run(scene, schema, module);
  }

  function changed() {
    runner.invalidate();
    runner.setStatus(text.changed);
  }

  async function openFile(input: HTMLInputElement) {
    const chosen = input.files?.[0];
    const editor = editorsFor(showing.current)[selected];
    if (!chosen || !editor) return;
    runner.invalidate();
    const expected = runner.generation();
    if (chosen.size > sizeLimit) {
      runner.fail(text.tooLarge);
      return;
    }
    try {
      const contents = await chosen.text();
      if (runner.generation() !== expected) return;
      editor.replace(contents);
      runner.reset(text.changed);
    } catch {
      if (runner.generation() === expected) runner.fail(text.failed);
    }
  }

  // The page chose which example opens before it was drawn; hydration starts from the lead.
  useLayoutEffect(() => {
    const chosen = document.documentElement.dataset.openingExample;
    const opening = examples.findIndex(({ id }) => id === chosen);
    if (opening > 0) show(opening);
  }, []);

  useEffect(
    () => () => {
      for (const made of editors.current.values()) for (const { view } of made) view.destroy();
      editors.current.clear();
    },
    [],
  );

  usePageHide(() => {
    if (language.current.kind === "connected") language.current.language.close();
  });

  // Run takes the Load button's place, and focus with it.
  useLayoutEffect(() => {
    if (stage === "editing") run.current?.focus();
  }, [stage]);

  const current = files[selected]!;

  return (
    <div class="playground" data-playground data-pagefind-ignore>
      <p>{text.description}</p>
      <p class="playground-example" hidden={!hydrated}>
        <label for="playground-example">{text.example}</label>
        <select
          id="playground-example"
          value={examples[shown]!.id}
          onChange={(event) =>
            pick(examples.findIndex(({ id }) => id === event.currentTarget.value))
          }
        >
          {examples.map(({ id, title }) => (
            <option key={id} value={id}>
              {title}
            </option>
          ))}
        </select>
      </p>
      <div class="playground-columns">
        <div class="playground-project">
          <Files
            examples={examples}
            shown={shown}
            selected={selected}
            select={setSelected}
            editing={stage === "editing"}
            hydrated={hydrated}
            label={text.files}
            figures={figures}
            host={(example, file, element) => {
              (hosts.current[example] ??= [])[file] = element;
            }}
          />
          {children}
          {languageFailed && <p class="notice">{text.languageFailed}</p>}
          <div class="playground-actions">
            <button
              type="button"
              data-load
              hidden={!hydrated || stage === "editing"}
              disabled={stage === "loading"}
              onClick={() => void load()}
            >
              {text.load}
            </button>
            <button
              type="button"
              data-run
              ref={run}
              hidden={stage !== "editing"}
              disabled={runner.busy}
              onClick={runScene}
            >
              {text.run}
            </button>
            <button
              type="button"
              data-reset
              hidden={stage !== "editing"}
              onClick={() => {
                const made = editorsFor(showing.current);
                files.forEach(({ text: original }, file) => made[file]?.replace(original));
                runner.reset(text.ready, examples[shown]!.values);
              }}
            >
              {text.reset}
            </button>
            <button
              type="button"
              data-stop
              hidden={stage !== "editing"}
              disabled={!runner.busy}
              onClick={runner.stop}
            >
              {text.stop}
            </button>
          </div>
          <div class="playground-files">
            <a
              href={`/examples/${examples[shown]!.id}/${current.name}`}
              download={current.name}
              data-astro-prefetch="false"
            >
              {text.download}
            </a>
            <div class="file-pick" hidden={stage !== "editing"}>
              <input
                id="playground-open"
                type="file"
                accept={current.language === "recite" ? ".recite,text/plain" : ".toml,text/plain"}
                onChange={(event) => void openFile(event.currentTarget)}
              />
              <label for="playground-open">{text.open}</label>
            </div>
          </div>
        </div>
        <Output text={text} runner={runner} hydrated={hydrated} editing={stage === "editing"} />
      </div>
    </div>
  );
}
