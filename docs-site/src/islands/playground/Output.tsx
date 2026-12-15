import { useLayoutEffect, useRef } from "preact/hooks";
import type { PlaygroundText } from "../../client/messages.ts";
import type { Runner } from "./runner.ts";

interface Props {
  text: PlaygroundText;
  runner: Runner;
  hydrated: boolean;
  /** Recite has loaded, so the game's answers can change a run. */
  editing: boolean;
}

/** The scene as it plays: the game's answers, the status, the transcript and the next steps. */
export function Output({ text, runner, hydrated, editing }: Props) {
  const { conditions, answers, fields, values, status, rows, controls, busy, outputs } = runner;
  const statusLine = useRef<HTMLParagraphElement>(null);
  const transcript = useRef<HTMLOListElement>(null);
  const replies = useRef<HTMLDivElement>(null);

  // Focus moves in the same commit as the output, before the reader can act; a later effect
  // could take focus back from a control they had already reached.
  useLayoutEffect(() => {
    if (outputs === 0) return;
    const next = replies.current?.querySelector<HTMLButtonElement>("button:not(:disabled)");
    const target = next ?? statusLine.current;
    target?.focus({ preventScroll: true });
    // On a narrow page the reply can sit below the fold, so it comes into view only if it isn't.
    target?.scrollIntoView({ block: "nearest" });
  }, [outputs]);

  useLayoutEffect(() => {
    const list = transcript.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [rows]);

  return (
    <div class="scene-script playground-output">
      <h3>{text.output}</h3>
      {editing && (conditions.length > 0 || fields.length > 0) && (
        <fieldset class="playground-conditions">
          <legend>{text.conditions}</legend>
          {/* A new value reads from the next line the scene shows. The fields are known from Load and
              lead, so the conditions a run adds come after them and move nothing. */}
          {fields.map((name) => (
            <label key={name} class="playground-value">
              <code>{name}</code>
              <input
                type="text"
                value={values[name] ?? ""}
                spellcheck={false}
                autocomplete="off"
                onInput={(event) => runner.fill(name, event.currentTarget.value)}
              />
            </label>
          ))}
          {conditions.map((name) => (
            <label key={name}>
              <input
                type="checkbox"
                checked={answers[name] ?? false}
                onChange={(event) => runner.answer(name, event.currentTarget.checked)}
              />
              <code>{name}</code>
            </label>
          ))}
        </fieldset>
      )}
      <p ref={statusLine} data-status role="status" tabindex={-1} hidden={!hydrated}>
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
      <div ref={replies} class="playground-actions" data-controls>
        {controls.map(({ label, command, disabled }, index) => (
          // A step in flight only defers the next one: the reply keeps its place, its look and
          // the reader's focus, and the runner takes no command until the step ends.
          <button
            key={`${outputs}-${index}`}
            type="button"
            disabled={disabled}
            aria-disabled={busy ? "true" : undefined}
            onClick={() => runner.send(command)}
          >
            {label}
          </button>
        ))}
      </div>
    </div>
  );
}
