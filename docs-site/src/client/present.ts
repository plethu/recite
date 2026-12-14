import type { PlaygroundText } from "./messages.ts";
import type { Command, Effect, Line, Output } from "./protocol.ts";

/** A transcript row: a spoken line, or a quiet note for effects and diagnostics. */
export type Entry =
  | { kind: "line"; text: string; speaker: string | null }
  | { kind: "note"; text: string };

/** A button that answers the scene's current output. */
export interface Control {
  label: string;
  command: Command;
  disabled: boolean;
}

export interface Presentation {
  entries: Entry[];
  controls: Control[];
  status: string;
}

/** What the playground shows for one output of the scene. */
export function present(output: Output, text: PlaygroundText): Presentation {
  const line = (value: Line): Entry => ({ kind: "line", text: value.text, speaker: value.speaker });
  const effect = (value: Effect): Entry => ({
    kind: "note",
    text: `${text.effect} ${value.mode} ${value.function}(${value.args
      .map((arg) => (arg.type === "string" ? JSON.stringify(arg.value) : String(arg.value)))
      .join(", ")})`,
  });
  switch (output.kind) {
    case "line":
      return {
        entries: [line(output.line)],
        controls: [{ label: text.next, command: { kind: "advance" }, disabled: false }],
        status: text.playing,
      };
    case "prompt":
      return {
        entries: output.line ? [line(output.line)] : [],
        controls: output.choices.map((choice) => ({
          label: choice.reason ? `${choice.text} (${choice.reason})` : choice.text,
          command: { kind: "select", id: choice.id },
          disabled: !choice.available,
        })),
        status: text.choose,
      };
    case "effect": {
      const blocking = output.effect.mode === "blocking";
      return {
        entries: [effect(output.effect)],
        controls: [
          {
            label: blocking ? text.acknowledge : text.next,
            command: { kind: blocking ? "acknowledge" : "advance" },
            disabled: false,
          },
        ],
        status: text.effect,
      };
    }
    case "end":
      return { entries: output.deferred_effects.map(effect), controls: [], status: text.ended };
    case "diagnostics":
      return {
        entries: output.diagnostics.map((diagnostic) => ({
          kind: "note",
          text: `${diagnostic.code} · ${diagnostic.span.start.line}:${diagnostic.span.start.column} · ${
            diagnostic.compatibility_message ?? diagnostic.code
          }`,
        })),
        controls: [],
        status: text.invalid,
      };
  }
}
