import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { PlaygroundText } from "../client/messages.ts";
import { present, type Control, type Entry } from "../client/present.ts";
import type { Command, Request, Response } from "../client/protocol.ts";
import { useHydrated } from "./hooks.ts";

const sizeLimit = 65_536;
// A looping dialogue can emit indefinitely; this is a view, not a save log.
const transcriptLimit = 100;

interface Props {
  source: string;
  text: PlaygroundText;
  /** What to show without script. */
  children?: ComponentChildren;
}

interface Row {
  key: number;
  entry: Entry;
}

/** The worker running a scene, and the request it is answering. */
interface Execution {
  worker: Worker | undefined;
  timer: ReturnType<typeof setTimeout> | undefined;
  /** Fences stale results: each request, and each abandoned one, takes the next number. */
  generation: number;
  busy: boolean;
  rows: number;
}

/**
 * The landing scene in an editor, run by Recite's real compiler and runtime in a worker. Without
 * script the source can still be read and downloaded.
 */
export default function Playground({ source: original, text, children }: Props) {
  const hydrated = useHydrated();
  const [status, setStatus] = useState(text.ready);
  const [rows, setRows] = useState<Row[]>([]);
  const [controls, setControls] = useState<Control[]>([]);
  const [busy, setBusy] = useState(false);
  // Counts the scene's outputs, so focus moves to the next control after each one.
  const [outputs, setOutputs] = useState(0);
  const execution = useRef<Execution>({
    worker: undefined,
    timer: undefined,
    generation: 0,
    busy: false,
    rows: 0,
  });
  // The editor keeps its own text, so its default content stays the scene the page was built with.
  const editor = useRef<HTMLTextAreaElement>(null);
  const statusLine = useRef<HTMLParagraphElement>(null);
  const transcript = useRef<HTMLOListElement>(null);
  const answers = useRef<HTMLDivElement>(null);

  // One worker serves every run, so the WASM module is instantiated once per page. It is
  // discarded only when it can't be trusted or interrupted: Stop, a timeout, an error or trap, or
  // a request still in flight when the run is abandoned.
  const discardWorker = () => {
    execution.current.worker?.terminate();
    execution.current.worker = undefined;
  };
  const markBusy = (value: boolean) => {
    execution.current.busy = value;
    setBusy(value);
  };
  const settle = () => {
    execution.current.generation += 1;
    clearTimeout(execution.current.timer);
    markBusy(false);
    setControls([]);
  };
  const invalidate = () => {
    if (execution.current.busy) discardWorker();
    settle();
  };
  const fail = (message: string) => {
    discardWorker();
    settle();
    setStatus(message);
  };
  const append = (entries: Entry[]) =>
    setRows((shown) =>
      [...shown, ...entries.map((entry) => ({ key: execution.current.rows++, entry }))].slice(
        -transcriptLimit,
      ),
    );

  function send(command: Command) {
    const state = execution.current;
    const worker = state.worker;
    if (state.busy || !worker) return;
    markBusy(true);
    setStatus(command.kind === "run" ? text.loadingCompiler : text.loading);
    const id = ++state.generation;
    const current = () => state.worker === worker && state.generation === id;
    const deadline = (milliseconds: number, message: string) => {
      clearTimeout(state.timer);
      state.timer = setTimeout(() => {
        if (current()) fail(message);
      }, milliseconds);
    };
    // The first run downloads the compiler, so it waits longer before giving up.
    if (command.kind === "run") deadline(60_000, text.downloadTimeout);
    else deadline(15_000, text.timeout);
    worker.onmessage = ({ data }: MessageEvent<Response>) => {
      if (!current() || data.id !== id) return;
      if (data.kind === "executing") {
        setStatus(text.loading);
        deadline(15_000, text.timeout);
        return;
      }
      clearTimeout(state.timer);
      markBusy(false);
      if (data.kind !== "output") {
        fail(data.kind === "trap" ? text.resourceLimit : data.message);
        return;
      }
      const shown = present(data.output, text);
      append(shown.entries);
      setControls(shown.controls);
      setStatus(shown.status);
      setOutputs((count) => count + 1);
    };
    worker.onerror = () => {
      if (current()) fail(text.failed);
    };
    worker.postMessage({ id, command } satisfies Request);
  }

  function runScene() {
    const source = editor.current?.value ?? "";
    invalidate();
    setRows([]);
    if (source.length > sizeLimit || new TextEncoder().encode(source).length > sizeLimit) {
      fail(text.tooLarge);
      return;
    }
    try {
      execution.current.worker ??= new Worker(new URL("../client/worker.ts", import.meta.url), {
        type: "module",
      });
      send({ kind: "run", source });
    } catch {
      fail(text.failed);
    }
  }

  async function openFile(input: HTMLInputElement) {
    const selected = input.files?.[0];
    if (!selected) return;
    invalidate();
    const expected = execution.current.generation;
    if (selected.size > sizeLimit) {
      fail(text.tooLarge);
      return;
    }
    try {
      const contents = await selected.text();
      if (execution.current.generation !== expected || !editor.current) return;
      editor.current.value = contents;
      setRows([]);
      setStatus(text.changed);
    } catch {
      if (execution.current.generation === expected) fail(text.failed);
    }
  }

  useEffect(() => {
    const leave = () => {
      discardWorker();
      settle();
    };
    addEventListener("pagehide", leave);
    return () => {
      removeEventListener("pagehide", leave);
      leave();
    };
  }, []);

  // Focus moves in the same commit as the output, before the reader can act; a later effect
  // could take focus back from a control they had already reached.
  useLayoutEffect(() => {
    if (outputs === 0) return;
    const next = answers.current?.querySelector<HTMLButtonElement>("button:not(:disabled)");
    (next ?? statusLine.current)?.focus({ preventScroll: true });
  }, [outputs]);

  useLayoutEffect(() => {
    const list = transcript.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [rows]);

  return (
    <div class="playground" data-playground data-pagefind-ignore>
      <p>{text.description}</p>
      <div class="playground-columns">
        <div>
          <label for="recite-source">{text.source}</label>
          <textarea
            id="recite-source"
            spellcheck={false}
            autocapitalize="off"
            rows={16}
            ref={editor}
            defaultValue={original}
            onInput={() => {
              invalidate();
              setStatus(text.changed);
            }}
          />
          <div class="playground-actions">
            <button type="button" data-run hidden={!hydrated} disabled={busy} onClick={runScene}>
              {text.run}
            </button>
            <button
              type="button"
              data-stop
              hidden={!hydrated}
              disabled={!busy}
              onClick={() => {
                discardWorker();
                settle();
                setStatus(text.stopped);
              }}
            >
              {text.stop}
            </button>
            <button
              type="button"
              data-reset
              hidden={!hydrated}
              onClick={() => {
                invalidate();
                if (editor.current) editor.current.value = original;
                setRows([]);
                setStatus(text.ready);
              }}
            >
              {text.reset}
            </button>
          </div>
          <div class="playground-files">
            <div class="file-pick">
              <input
                id="recite-file"
                type="file"
                accept=".recite,text/plain"
                disabled={!hydrated}
                onChange={(event) => void openFile(event.currentTarget)}
              />
              <label for="recite-file">{text.open}</label>
            </div>
            <a href="/examples/shop.recite" download="shop.recite">
              {text.download}
            </a>
          </div>
          {children}
        </div>
        <div class="scene-script playground-output">
          <h3>{text.output}</h3>
          <p ref={statusLine} data-status role="status" tabindex={-1}>
            {status}
          </p>
          {/* Lines are set as a manuscript: the speaker in a margin label, then the words.
              Effects and diagnostics read as quiet source notes. */}
          <ol
            ref={transcript}
            data-transcript
            tabindex={0}
            aria-live="polite"
            aria-relevant="additions"
            aria-label={text.transcript}
          >
            {rows.map(({ key, entry }) => (
              <li key={key}>
                {entry.kind === "line" && entry.speaker && (
                  <>
                    <span class="speaker">{entry.speaker}</span>
                    <span class="visually-hidden">: </span>
                  </>
                )}
                <span class={entry.kind === "note" ? "notice" : undefined}>{entry.text}</span>
              </li>
            ))}
          </ol>
          <div ref={answers} class="playground-actions" data-controls>
            {controls.map(({ label, command, disabled }, index) => (
              <button
                key={`${outputs}-${index}`}
                type="button"
                disabled={busy || disabled}
                onClick={() => send(command)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
