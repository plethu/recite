export interface Result {
  url: string;
  excerpt: string;
  meta: { title?: string; section?: string };
}

interface Pagefind {
  init(): Promise<void>;
  debouncedSearch(
    term: string,
    options?: object,
    timeout?: number,
  ): Promise<{ results: { data(): Promise<Result> }[] } | null>;
}

let loading: Promise<Pagefind> | undefined;
let attempts = 0;

/** Pagefind's own module, loaded once; after a failure the next call fetches it again from a
 * fresh URL, so the browser doesn't reuse the failed request. */
export function pagefind() {
  loading ??= load().catch((error: unknown) => {
    loading = undefined;
    throw error;
  });
  return loading;
}

async function load() {
  const url = `/pagefind/pagefind.js${attempts > 0 ? `?retry=${attempts}` : ""}`;
  attempts += 1;
  const module = (await import(/* @vite-ignore */ url)) as Pagefind;
  await module.init();
  return module;
}
