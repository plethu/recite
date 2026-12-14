import { useRef, useState } from "preact/hooks";
import type { SearchText } from "../client/messages.ts";
import { pagefind, type Result } from "../client/pagefind.ts";
import { useHydrated } from "./hooks.ts";

// Rows render at most this many results; the count still reports every match.
const shownResults = 30;

interface Found {
  term: string;
  results: Result[];
  count: number;
}

const nothing: Found = { term: "", results: [], count: 0 };

function countText(text: SearchText, { term, count }: Found) {
  if (!term.trim()) return "";
  if (count === 0) return text.empty;
  if (count === 1) return text.one;
  return text.many.replace("{count}", String(count));
}

/**
 * A Writer picker: a field well beside a close icon, one 32px row per result, the active row's
 * excerpt in a detail area, and a hint line. It renders Pagefind's results itself, because
 * Pagefind's unlayered stylesheet would outrank the site's layers. Without script the trigger
 * stays hidden.
 */
export default function Search({ text }: { text: SearchText }) {
  const hydrated = useHydrated();
  const trigger = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const [found, setFound] = useState(nothing);
  const [ready, setReady] = useState(false);
  const [loadStatus, setLoadStatus] = useState("");
  // The row whose excerpt shows: the one Enter would open.
  const [active, setActive] = useState(0);

  const rows = () => [...(list.current?.querySelectorAll("a") ?? [])];

  async function search(term: string) {
    const results = await (await pagefind()).debouncedSearch(term, {}, 120);
    if (!results) return;
    const shown = await Promise.all(results.results.slice(0, shownResults).map((r) => r.data()));
    if (input.current?.value !== term) return;
    setFound({ term, results: shown, count: results.results.length });
    setActive(0);
  }

  async function open() {
    dialog.current?.showModal();
    if (!ready) {
      setLoadStatus(text.loading);
      try {
        await pagefind();
      } catch {
        setLoadStatus(text.failed);
        return;
      }
      setReady(true);
      setLoadStatus("");
    }
    if (!dialog.current?.open || !input.current) return;
    input.current.focus();
    input.current.select();
    if (input.current.value) void search(input.current.value);
  }

  function onInputKey(event: KeyboardEvent) {
    const first = rows()[0];
    if (!first) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      first.focus();
    } else if (event.key === "Enter") {
      event.preventDefault();
      first.click();
    }
  }

  function onListKey(event: KeyboardEvent) {
    const all = rows();
    const index = all.indexOf(document.activeElement as HTMLAnchorElement);
    if (index < 0) return;
    if (event.key === "ArrowDown" && index < all.length - 1) {
      event.preventDefault();
      all[index + 1]!.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      (index === 0 ? input.current : all[index - 1])?.focus();
    }
  }

  const excerpt = found.results[active]?.excerpt;
  return (
    <>
      {/* Writer's pickers open from a field-like control; this is a button styled as that field. */}
      <button
        ref={trigger}
        class="search-field"
        type="button"
        data-search-trigger
        hidden={!hydrated}
        onClick={() => void open()}
      >
        <SearchIcon />
        <span>{text.label}</span>
      </button>
      <dialog
        ref={dialog}
        id="search-dialog"
        aria-label={text.dialog}
        data-pagefind-ignore
        onClose={() => trigger.current?.focus()}
      >
        <div class="picker-head">
          <div class="picker-field">
            <SearchIcon />
            <label class="visually-hidden" for="documentation-search">
              {text.label}
            </label>
            <input
              ref={input}
              id="documentation-search"
              type="text"
              autocomplete="off"
              spellcheck={false}
              placeholder={text.placeholder}
              onInput={(event) => {
                if (ready) void search(event.currentTarget.value);
              }}
              onKeyDown={onInputKey}
              onFocus={() => setActive(0)}
            />
          </div>
          <form method="dialog">
            <button class="picker-close" aria-label={text.close}>
              <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
                <path d="m4 4 8 8m0-8-8 8" />
              </svg>
            </button>
          </form>
        </div>
        <ul
          ref={list}
          class="picker-results"
          data-search-results
          aria-label={text.results}
          onKeyDown={onListKey}
        >
          {found.results.map((result, index) => (
            <li key={result.url}>
              <a
                href={result.url}
                aria-describedby={`search-section-${index}`}
                onFocus={() => setActive(index)}
              >
                {result.meta.title ?? result.url}
              </a>
              <span id={`search-section-${index}`}>{result.meta.section ?? "Recite"}</span>
            </li>
          ))}
        </ul>
        {/* Excerpts come from this site's own index; Pagefind escapes the text and adds only
            <mark>. */}
        <p
          class="picker-detail"
          id="search-detail"
          data-search-detail
          hidden={!excerpt}
          dangerouslySetInnerHTML={{ __html: excerpt ?? "" }}
        />
        <p class="picker-foot">
          <span data-search-status role="status">
            {loadStatus || countText(text, found)}
          </span>
          <span>{text.hint}</span>
        </p>
      </dialog>
    </>
  );
}

function SearchIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <circle cx="6.75" cy="6.75" r="4.75" />
      <path d="m10.25 10.25 4 4" />
    </svg>
  );
}
