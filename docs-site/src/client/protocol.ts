// Site-private projection of the Rust host. Never interpret Recite source here.
export interface Line {
  id: string;
  text: string;
  speaker: string | null;
}
interface Choice {
  id: string;
  text: string;
  available: boolean;
  reason: string | null;
}
export interface Effect {
  id: string;
  function: string;
  mode: "immediate" | "blocking" | "deferred";
  args: { type: string; value: string | number | boolean }[];
}
interface Diagnostic {
  code: string;
  compatibility_message: string | null;
  span: { start: { line: number; column: number } };
}
export type Output =
  | { kind: "line"; line: Line }
  | { kind: "prompt"; line: Line | null; choices: Choice[] }
  | { kind: "effect"; effect: Effect }
  | { kind: "end"; deferred_effects: Effect[] }
  | { kind: "diagnostics"; diagnostics: Diagnostic[] };
export type Command =
  // The page's compiled module travels with each run, for a worker that hasn't instantiated it.
  | { kind: "run"; scene: string; schema: string; module: WebAssembly.Module }
  | { kind: "advance" }
  | { kind: "select"; id: string }
  // The visitor changed an answer while a prompt waits.
  | { kind: "recheck" }
  | { kind: "acknowledge" };
/** A condition the visitor can answer: with a checkbox, or, for an `…_at_least` condition taking
 * one number, with the level of the stat that number is compared against. */
export type Question =
  | { name: string; question: "toggle" }
  | { name: string; question: "level"; stat: string };
/** The visitor's answers by condition: yes or no, or a level. */
export type Answers = Record<string, boolean | number>;

/** Each step carries the visitor's current answers to the schema's conditions, and the text the
 * scene's values read as. */
export type Request = {
  id: number;
  command: Command;
  conditions: Answers;
  values: Record<string, string>;
};
export type Response = { id: number } & (
  | { kind: "executing" }
  | { kind: "output"; output: Output }
  // A run also names the schema's conditions and the scene's text values, so the visitor can
  // answer them.
  | { kind: "started"; conditions: Question[]; values: string[]; output: Output }
  | { kind: "error"; message: string }
  | { kind: "trap" }
);
