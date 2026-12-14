/** Shows each server-rendered tab row and switches its panels; without it, every panel shows. */
export function setupTabs() {
  for (const list of document.querySelectorAll<HTMLElement>('[role="tablist"][hidden]')) {
    enhance(list);
  }
}

function enhance(list: HTMLElement) {
  const tabs = [...list.querySelectorAll<HTMLButtonElement>('[role="tab"]')];
  const panelOf = (tab: HTMLButtonElement) =>
    document.getElementById(tab.getAttribute("aria-controls")!)!;

  function select(tab: HTMLButtonElement) {
    for (const each of tabs) {
      const selected = each === tab;
      each.ariaSelected = String(selected);
      each.tabIndex = selected ? 0 : -1;
      panelOf(each).hidden = !selected;
    }
    reveal(tab);
  }

  // Scrolls the row only, so choosing a tab never moves the page. The row's scroll padding keeps
  // the tab clear of the faded edge.
  function reveal(tab: HTMLElement) {
    const margin = parseFloat(getComputedStyle(list).scrollPaddingInlineStart) || 0;
    const row = list.getBoundingClientRect();
    const box = tab.getBoundingClientRect();
    if (box.left < row.left + margin) list.scrollLeft -= row.left + margin - box.left;
    else if (box.right > row.right - margin) list.scrollLeft += box.right - (row.right - margin);
  }

  function markOverflow() {
    const end = list.scrollWidth - list.clientWidth;
    list.toggleAttribute("data-more-before", list.scrollLeft > 1);
    list.toggleAttribute("data-more-after", list.scrollLeft < end - 1);
  }

  const keys: Record<string, (index: number) => number> = {
    ArrowRight: (index) => (index + 1) % tabs.length,
    ArrowLeft: (index) => (index - 1 + tabs.length) % tabs.length,
    Home: () => 0,
    End: () => tabs.length - 1,
  };

  function fromHash() {
    const tab = tabs.find((each) => `#${each.getAttribute("aria-controls")}` === location.hash);
    if (!tab) return;
    select(tab);
    list.closest("section")?.scrollIntoView();
  }

  for (const tab of tabs) {
    const panel = panelOf(tab);
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
    if (!panel.querySelector("a[href], button, input, select, textarea")) panel.tabIndex = 0;
    // The tab names the panel now; its heading stays for heading navigation.
    panel.querySelector("h3")?.classList.add("visually-hidden");
    tab.addEventListener("click", () => select(tab));
  }
  list.addEventListener("keydown", (event) => {
    const next = keys[event.key];
    const index = tabs.indexOf(event.target as HTMLButtonElement);
    if (!next || index < 0) return;
    event.preventDefault();
    const tab = tabs[next(index)]!;
    select(tab);
    tab.focus();
  });
  list.addEventListener("scroll", markOverflow, { passive: true });
  new ResizeObserver(markOverflow).observe(list);
  addEventListener("hashchange", fromHash);

  list.hidden = false;
  select(tabs.find((tab) => tab.ariaSelected === "true") ?? tabs[0]!);
  fromHash();
}
