import { useRef } from "preact/hooks";
import type { PlaygroundText } from "../../client/messages.ts";
import { GameAnswers } from "./GameAnswers.tsx";
import { Replies } from "./Replies.tsx";
import type { Runner } from "./runner.ts";
import { Transcript } from "./Transcript.tsx";

interface Props {
  text: PlaygroundText;
  runner: Runner;
  hydrated: boolean;
  /** Recite has loaded, so the game's answers can change a run. */
  editing: boolean;
}

/** The scene as it plays: the game's answers, the status, the transcript and the next steps. */
export function Output({ text, runner, hydrated, editing }: Props) {
  const statusLine = useRef<HTMLParagraphElement>(null);
  return (
    <div class="scene-script playground-output">
      <h3>{text.output}</h3>
      {editing && <GameAnswers legend={text.conditions} runner={runner} />}
      <p ref={statusLine} data-status role="status" tabindex={-1} hidden={!hydrated}>
        {runner.status}
      </p>
      <Transcript label={text.transcript} rows={runner.rows} />
      <Replies runner={runner} fallback={statusLine} />
    </div>
  );
}
