import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { useHydrated } from "./hooks.ts";
import { TabList, type Tab } from "./TabList.tsx";

interface Props {
  tabs: Tab[];
  labelledBy: string;
  /** The panels, as server HTML in tab order. */
  children?: ComponentChildren;
}

/**
 * A tab row over server-rendered panels. Without script the row stays hidden and every panel reads
 * as a headed section; with it, each panel becomes its tab's and only the chosen one shows.
 */
export default function ToolTabs({ tabs, labelledBy, children }: Props) {
  const hydrated = useHydrated();
  const [selected, setSelected] = useState(0);
  const list = useRef<HTMLDivElement>(null);

  // The panels stay server HTML, so the island names them as tab panels once it runs.
  useEffect(() => {
    tabs.forEach(({ id }) => {
      const panel = document.getElementById(id);
      if (!panel) return;
      panel.setAttribute("role", "tabpanel");
      panel.setAttribute("aria-labelledby", `${id}-tab`);
      if (!panel.querySelector("a[href], button, input, select, textarea")) panel.tabIndex = 0;
      // The tab names the panel now; its heading stays for heading navigation.
      panel.querySelector("h3")?.classList.add("visually-hidden");
    });
  }, [tabs]);

  useLayoutEffect(() => {
    if (!hydrated) return;
    tabs.forEach(({ id }, index) => {
      const panel = document.getElementById(id);
      if (panel) panel.hidden = index !== selected;
    });
    const tab = list.current?.querySelector<HTMLElement>('[aria-selected="true"]');
    if (tab && list.current) reveal(list.current, tab);
  }, [hydrated, selected, tabs]);

  // A link to a panel, on arrival or later, opens its tab and brings the comparison into view.
  useEffect(() => {
    const fromHash = () => {
      const index = tabs.findIndex(({ id }) => `#${id}` === location.hash);
      if (index < 0) return;
      setSelected(index);
      // After the other panels have closed, so the comparison's place is final.
      requestAnimationFrame(() => list.current?.closest("section")?.scrollIntoView());
    };
    fromHash();
    addEventListener("hashchange", fromHash);
    return () => removeEventListener("hashchange", fromHash);
  }, [tabs]);

  useEffect(() => {
    const row = list.current;
    if (!row) return;
    const markOverflow = () => {
      const end = row.scrollWidth - row.clientWidth;
      row.toggleAttribute("data-more-before", row.scrollLeft > 1);
      row.toggleAttribute("data-more-after", row.scrollLeft < end - 1);
    };
    const observer = new ResizeObserver(markOverflow);
    observer.observe(row);
    row.addEventListener("scroll", markOverflow, { passive: true });
    return () => {
      observer.disconnect();
      row.removeEventListener("scroll", markOverflow);
    };
  }, []);

  return (
    <>
      <TabList
        tabs={tabs}
        selected={selected}
        select={setSelected}
        name={{ "aria-labelledby": labelledBy }}
        hidden={!hydrated}
        listRef={list}
      />
      {children}
    </>
  );
}

// Scrolls the row only, so choosing a tab never moves the page. The row's scroll padding keeps the
// tab clear of the faded edge.
function reveal(row: HTMLElement, tab: HTMLElement) {
  const margin = parseFloat(getComputedStyle(row).scrollPaddingInlineStart) || 0;
  const bounds = row.getBoundingClientRect();
  const box = tab.getBoundingClientRect();
  if (box.left < bounds.left + margin) row.scrollLeft -= bounds.left + margin - box.left;
  else if (box.right > bounds.right - margin) row.scrollLeft += box.right - (bounds.right - margin);
}
