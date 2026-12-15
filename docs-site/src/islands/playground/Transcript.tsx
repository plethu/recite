import { useLayoutEffect, useRef } from "preact/hooks";
import type { Entry } from "../../client/present.ts";
import type { Row } from "./runner.ts";

interface Props {
  label: string;
  rows: Row[];
}

/**
 * Lines set as a manuscript: the speaker in a margin label, then the words. Effects and
 * diagnostics read as quiet source notes. The newest row stays in view.
 */
export function Transcript({ label, rows }: Props) {
  const list = useRef<HTMLOListElement>(null);
  useLayoutEffect(() => {
    const element = list.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [rows]);
  return (
    <ol
      ref={list}
      data-transcript
      tabindex={0}
      aria-live="polite"
      aria-relevant="additions"
      aria-label={label}
    >
      {rows.map(({ key, entry }) => (
        <li key={key}>
          <TranscriptEntry entry={entry} />
        </li>
      ))}
    </ol>
  );
}

function TranscriptEntry({ entry }: { entry: Entry }) {
  switch (entry.kind) {
    case "line":
      return (
        <>
          {entry.speaker && <Speaker name={entry.speaker} />}
          <span>{entry.text}</span>
        </>
      );
    case "note":
      return <span class="notice">{entry.text}</span>;
  }
}

function Speaker({ name }: { name: string }) {
  return (
    <>
      <span class="speaker">{name}</span>
      <span class="visually-hidden">: </span>
    </>
  );
}
