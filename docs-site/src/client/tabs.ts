/** Turns each `[data-tabs]` group's headed `[data-tab-panel]` sections into tabs. */
export function setupTabs() {
  for (const group of document.querySelectorAll<HTMLElement>("[data-tabs]")) enhance(group);
}

const focusable = "a[href], button, input, select, textarea, [tabindex]";

const keyTargets: Record<string, (current: number, count: number) => number> = {
  ArrowRight: (current) => current + 1,
  ArrowLeft: (current) => current - 1,
  Home: () => 0,
  End: (_, count) => count - 1,
};

function enhance(group: HTMLElement) {
  const panels = [...group.querySelectorAll<HTMLElement>("[data-tab-panel]")];
  const headings = panels.map((panel) => panel.querySelector("h3"));
  if (panels.length < 2 || headings.some((heading) => !heading)) return;

  const list = document.createElement("div");
  list.setAttribute("role", "tablist");
  const label = group.getAttribute("aria-labelledby");
  if (label) list.setAttribute("aria-labelledby", label);
  const tabs = panels.map((panel, index) => {
    const heading = headings[index]!;
    const tab = document.createElement("button");
    tab.type = "button";
    tab.id = `${panel.id}-tab`;
    tab.textContent = heading.textContent;
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-controls", panel.id);
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
    if (!panel.querySelector(focusable)) panel.tabIndex = 0;
    // The tab now shows the name; the heading stays for heading navigation.
    heading.classList.add("visually-hidden");
    list.append(tab);
    return tab;
  });
  panels[0]!.before(list);

  function select(index: number) {
    tabs.forEach((tab, position) => {
      const selected = position === index;
      tab.setAttribute("aria-selected", String(selected));
      tab.tabIndex = selected ? 0 : -1;
      panels[position]!.hidden = !selected;
    });
  }
  list.addEventListener("click", (event) => {
    const clicked = (event.target as Element).closest("[role=tab]");
    const index = tabs.findIndex((tab) => tab === clicked);
    if (index >= 0) select(index);
  });
  list.addEventListener("keydown", (event) => {
    const target = keyTargets[event.key];
    const current = tabs.indexOf(event.target as HTMLButtonElement);
    if (!target || current < 0) return;
    event.preventDefault();
    const next = (target(current, tabs.length) + tabs.length) % tabs.length;
    select(next);
    tabs[next]!.focus();
  });
  const linked = () => panels.findIndex((panel) => `#${panel.id}` === location.hash);
  select(Math.max(linked(), 0));
  if (linked() >= 0) group.scrollIntoView();
  addEventListener("hashchange", () => {
    const index = linked();
    if (index < 0) return;
    select(index);
    group.scrollIntoView();
  });
}
