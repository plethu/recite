import { signal } from "@preact/signals-core";

export type ThemeChoice = "auto" | "light" | "dark";

const storageKey = "theme";

function stored(): ThemeChoice {
  try {
    const choice = localStorage.getItem(storageKey);
    if (choice === "light" || choice === "dark") return choice;
  } catch {
    // Storage is optional, and absent while islands render on the server.
  }
  return "auto";
}

/** The reader's theme choice, shared by the header's control and the menu's. */
export const theme = signal<ThemeChoice>(stored());

export function chooseTheme(choice: ThemeChoice) {
  theme.value = choice;
  try {
    localStorage.setItem(storageKey, choice);
  } catch {
    // The choice still holds for this page.
  }
}

let following = false;

/** Keeps the page's theme in step with the choice and, on System, with the OS. */
export function followTheme() {
  if (following) return;
  following = true;
  const media = matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    const choice = theme.value;
    document.documentElement.dataset.theme =
      choice === "auto" ? (media.matches ? "dark" : "light") : choice;
  };
  media.addEventListener("change", apply);
  theme.subscribe(apply);
}
