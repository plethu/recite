import type { RefObject } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import type { Runner } from "./runner.ts";

interface Props {
  runner: Runner;
  /** Takes focus when an output leaves no reply to choose. */
  fallback: RefObject<HTMLElement | null>;
}

/** The next steps the scene's current output allows. */
export function Replies({ runner, fallback }: Props) {
  const { controls, outputs, busy } = runner;
  const actions = useRef<HTMLDivElement>(null);

  // Focus moves in the same commit as the output, before the reader can act; a later effect
  // could take focus back from a control they had already reached.
  useLayoutEffect(() => {
    if (outputs === 0) return;
    const next = actions.current?.querySelector<HTMLButtonElement>("button:not(:disabled)");
    const target = next ?? fallback.current;
    target?.focus({ preventScroll: true });
    // On a narrow page the reply can sit below the fold, so it comes into view only if it isn't.
    target?.scrollIntoView({ block: "nearest" });
  }, [outputs]);

  return (
    <div ref={actions} class="playground-actions" data-controls>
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
  );
}
