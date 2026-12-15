// Islands get their strings as props, so the English catalogue never ships to the browser.
export const playgroundMessageNames = [
  "description",
  "files",
  "example",
  "conditions",
  "languageFailed",
  "load",
  "unloaded",
  "run",
  "stop",
  "reset",
  "download",
  "open",
  "output",
  "transcript",
  "ready",
  "loading",
  "loadingRecite",
  "loadFailed",
  "resourceLimit",
  "timeout",
  "failed",
  "tooLarge",
  "changed",
  "stopped",
  "next",
  "playing",
  "choose",
  "rechecked",
  "effect",
  "acknowledge",
  "ended",
  "invalid",
] as const;

export type PlaygroundText = Record<(typeof playgroundMessageNames)[number], string>;

export const searchMessageNames = [
  "label",
  "placeholder",
  "dialog",
  "close",
  "results",
  "hint",
  "loading",
  "failed",
  "empty",
  "one",
  "many",
] as const;

export type SearchText = Record<(typeof searchMessageNames)[number], string>;
