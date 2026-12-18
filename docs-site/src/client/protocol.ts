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
  // The visitor changed a condition while a prompt waits.
  | { kind: "recheck" }
  | { kind: "acknowledge" };
/** A condition the visitor can set: with a checkbox, or, for an `…_at_least` condition taking
 * one number, with the level of the stat that number is compared against. */
export type ConditionControl =
  | { name: string; control: "toggle" }
  | { name: string; control: "level"; stat: string };
/** The visitor's value for each condition: yes or no, or a level. */
export type ConditionValues = Record<string, boolean | number>;

/** Each step carries the visitor's current values for the schema's conditions, and the text the
 * scene's values read as. */
export type Request = {
  id: number;
  command: Command;
  conditions: ConditionValues;
  values: Record<string, string>;
};
export type Response = { id: number } & (
  | { kind: "executing" }
  | { kind: "output"; output: Output }
  // A run also names the schema's conditions and the scene's text values, so the visitor can
  // set them.
  | { kind: "started"; conditions: ConditionControl[]; values: string[]; output: Output }
  | { kind: "error"; message: string }
  | { kind: "trap" }
);
