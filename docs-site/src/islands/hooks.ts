import type { ReadonlySignal } from "@preact/signals-core";
import { useEffect, useState } from "preact/hooks";

/**
 * False while an island hydrates its server HTML, true from the next render. Hydration keeps the
 * server's attributes and form values, so anything that depends on the browser waits for this.
 */
export function useHydrated() {
  const [hydrated, setHydrated] = useState(false);
  useEffect(() => setHydrated(true), []);
  return hydrated;
}

/** Run `leave` when the page is left or the island unmounts, whichever comes first. */
export function usePageHide(leave: () => void) {
  useEffect(() => {
    addEventListener("pagehide", leave);
    return () => {
      removeEventListener("pagehide", leave);
      leave();
    };
  }, []);
}

/**
 * A shared signal's value, rendering again when it changes. This stands in for `@preact/signals`,
 * whose automatic tracking costs more on every page than the few values islands read.
 */
export function useValue<T>(source: ReadonlySignal<T>): T {
  const [value, setValue] = useState(source.value);
  // Subscribing reports the current value at once, catching any change before the effect ran.
  useEffect(() => source.subscribe((next) => setValue(() => next)), [source]);
  return value;
}
