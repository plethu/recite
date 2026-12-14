import { text } from "../content/messages.ts";
import { modes as links } from "./modes.ts";

const themes = [
  ["auto", text("ui.system")],
  ["light", text("ui.light")],
  ["dark", text("ui.dark")],
] as const;

function current(url: string, href: string, sections: string[]) {
  if (url === href) return "page";
  return sections.some((section) => url.startsWith(section)) ? "true" : undefined;
}

// A one-of choice is a segment track, as in Writer. Each instance needs its own radio name.
function ThemeSelector({ name }: { name: string }) {
  return (
    <fieldset class="theme-control segments" data-theme-select>
      <legend class="visually-hidden">{text("ui.theme")}</legend>
      {themes.map(([value, label]) => (
        <label>
          <input type="radio" name={name} value={value} checked={value === "auto"} />
          <span>{label}</span>
        </label>
      ))}
    </fieldset>
  );
}

// Writer's pickers open from a field-like control; this is a button styled as that field.
function SearchField() {
  return (
    <button class="search-field" type="button" data-search-trigger hidden>
      <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
        <circle cx="6.75" cy="6.75" r="4.75" />
        <path d="m10.25 10.25 4 4" />
      </svg>
      <span>{text("search.label")}</span>
    </button>
  );
}

// The GitHub mark is Octicons' mark-github (MIT).
function SourceLink() {
  return (
    <a class="source-link" href="https://github.com/plethu/recite" aria-label={text("ui.source")}>
      <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
        <path d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z" />
      </svg>
    </a>
  );
}

export function Header({ wordmark, url }: { wordmark: string; url: string }) {
  return (
    <div class="recite-header">
      <a class="brand" href="/" aria-label="Recite home">
        <span aria-hidden="true" dangerouslySetInnerHTML={{ __html: wordmark }} />
      </a>
      <SearchField />
      <PrimaryNavigation className="desktop-nav" url={url} />
      <div class="desktop-theme">
        <ThemeSelector name="theme" />
      </div>
      <SourceLink />
      <button class="menu-toggle" type="button" popovertarget="global-menu" aria-label="Site menu">
        Menu
      </button>
      <div id="global-menu" class="slip" popover="auto">
        <PrimaryNavigation url={url} />
        <ThemeSelector name="theme-menu" />
      </div>
    </div>
  );
}

function PrimaryNavigation({ className, url }: { className?: string; url: string }) {
  return (
    <nav class={className} aria-label="Main navigation">
      {links.map(({ href, title, sections }) => (
        <a href={href} aria-current={current(url, href, sections)}>
          {title}
        </a>
      ))}
    </nav>
  );
}
