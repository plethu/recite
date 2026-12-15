import type { ComponentChildren } from "preact";
import { useRef } from "preact/hooks";
import type { Example } from "../Playground.tsx";

export type Figures = {
  /** Each example's files prerendered as highlighted code blocks, shown until the editors load. */
  [slot: `scene${number}` | `schema${number}`]: ComponentChildren;
};

const tabKeys: Record<string, (index: number, count: number) => number> = {
  ArrowRight: (index, count) => (index + 1) % count,
  ArrowLeft: (index, count) => (index - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

interface Props {
  examples: Example[];
  shown: number;
  selected: number;
  select: (file: number) => void;
  /** The editors have replaced the prerendered files. */
  editing: boolean;
  hydrated: boolean;
  label: string;
  figures: Figures;
  /** Receives the element each example's editor for each file draws into. */
  host: (example: number, file: number, element: HTMLDivElement) => void;
}

/**
 * The shown example's files, a tab each. Every example's prerendered files and editor hosts stay
 * in the page, so changing example only changes which are hidden.
 */
export function Files({
  examples,
  shown,
  selected,
  select,
  editing,
  hydrated,
  label,
  figures,
  host,
}: Props) {
  const tabs = useRef<HTMLButtonElement[]>([]);
  const files = examples[shown]!.files;

  function onTabKey(event: KeyboardEvent) {
    const next = tabKeys[event.key];
    const index = tabs.current.indexOf(event.target as HTMLButtonElement);
    if (!next || index < 0) return;
    event.preventDefault();
    const chosen = next(index, files.length);
    select(chosen);
    tabs.current[chosen]?.focus();
  }

  return (
    <>
      <div role="tablist" aria-label={label} hidden={!hydrated} onKeyDown={onTabKey}>
        {files.map(({ name }, index) => (
          <button
            key={name}
            ref={(button) => {
              if (button) tabs.current[index] = button;
            }}
            type="button"
            role="tab"
            id={`playground-file-${index}-tab`}
            aria-controls={`playground-file-${index}`}
            aria-selected={index === selected ? "true" : "false"}
            tabIndex={index === selected ? 0 : -1}
            onClick={() => select(index)}
          >
            {name}
          </button>
        ))}
      </div>
      {/* Without script both files read in order, with no tabs to choose between them. */}
      {files.map((_, file) => (
        <div
          key={file}
          class="playground-file"
          role={hydrated ? "tabpanel" : undefined}
          id={`playground-file-${file}`}
          aria-labelledby={hydrated ? `playground-file-${file}-tab` : undefined}
          hidden={hydrated && file !== selected}
        >
          {examples.map(({ id }, index) => (
            <div
              key={id}
              class="markdown-content"
              data-example={id}
              hidden={index !== shown || editing}
            >
              {figures[file === 0 ? (`scene${index}` as const) : (`schema${index}` as const)]}
            </div>
          ))}
          {examples.map(({ id }, index) => (
            <div
              key={id}
              ref={(element) => {
                if (element) host(index, file, element);
              }}
              class="playground-editor"
              hidden={index !== shown || !editing}
            />
          ))}
        </div>
      ))}
    </>
  );
}
