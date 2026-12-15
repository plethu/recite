import type { Ref } from "preact";
import { useRef } from "preact/hooks";

export interface Tab {
  /** The ID of the tab's panel; the tab's own ID adds `-tab`. */
  id: string;
  title: string;
}

interface Props {
  tabs: Tab[];
  selected: number;
  select: (index: number) => void;
  name: { "aria-label": string } | { "aria-labelledby": string };
  hidden: boolean;
  listRef?: Ref<HTMLDivElement>;
}

const keys: Record<string, (index: number, count: number) => number> = {
  ArrowRight: (index, count) => (index + 1) % count,
  ArrowLeft: (index, count) => (index - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

/** A row of tabs as the ARIA tabs pattern has it: arrows, Home and End move and select. */
export function TabList({ tabs, selected, select, name, hidden, listRef }: Props) {
  const buttons = useRef<HTMLButtonElement[]>([]);

  function onKeyDown(event: KeyboardEvent) {
    const next = keys[event.key];
    const index = buttons.current.indexOf(event.target as HTMLButtonElement);
    if (!next || index < 0) return;
    event.preventDefault();
    const chosen = next(index, tabs.length);
    select(chosen);
    buttons.current[chosen]?.focus();
  }

  return (
    <div ref={listRef ?? null} role="tablist" {...name} hidden={hidden} onKeyDown={onKeyDown}>
      {tabs.map(({ id, title }, index) => (
        <button
          key={id}
          ref={(button) => {
            if (button) buttons.current[index] = button;
          }}
          type="button"
          role="tab"
          id={`${id}-tab`}
          aria-controls={id}
          aria-selected={index === selected ? "true" : "false"}
          tabIndex={index === selected ? 0 : -1}
          onClick={() => select(index)}
        >
          {title}
        </button>
      ))}
    </div>
  );
}
