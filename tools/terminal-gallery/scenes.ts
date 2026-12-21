// Representative terminal sessions. Each step optionally sends keystrokes, waits for the screen to
// settle, then optionally captures it. Fixtures are copied to a scratch directory first, so
// setup commands may write into them.

interface Step {
  send?: string;
  capture?: string;
  note?: string;
}

export interface Scene {
  id: string;
  title: string;
  fixture?: string;
  setup?: string[][];
  args: string[];
  cols: number;
  rows: number;
  steps: Step[];
  variants?: string[];
  expectExit?: boolean;
}

const ENTER = "\r";
const DOWN = "\u001b[B";

const V1_PACK = { fixture: "fixtures/realistic/v1-pack" };

export const SCENES: Scene[] = [
  {
    id: "play-plain",
    title: "recite play, plain",
    ...V1_PACK,
    args: ["play", "--ui", "plain"],
    cols: 80,
    rows: 40,
    steps: [
      { capture: "ack", note: "Opening effects, waiting on a blocking effect." },
      { send: ENTER },
      {
        send: `n${ENTER}`,
        capture: "condition",
        note: "One condition given a value, the next waiting.",
      },
      { send: `y${ENTER}`, capture: "choice", note: "First choice, with an unavailable option." },
      { send: `9${ENTER}`, capture: "invalid", note: "An out-of-range choice number." },
      { send: `2${ENTER}` },
      {
        send: `steady${ENTER}`,
        capture: "enum",
        note: "Enum condition given a value, a spoken line.",
      },
      { send: `y${ENTER}` },
      { send: `y${ENTER}` },
      {
        send: `1${ENTER}`,
        capture: "run-of-lines",
        note: "Several lines in a row, then a choice.",
      },
    ],
  },
  {
    id: "play-tui",
    title: "recite play, TUI",
    ...V1_PACK,
    args: ["play", "--ui", "tui"],
    cols: 80,
    rows: 30,
    steps: [
      { capture: "ack", note: "Waiting on a blocking effect." },
      { send: ENTER, capture: "condition", note: "A yes/no condition." },
      { send: "n" },
      { send: "y", capture: "choice", note: "First choice, with an unavailable option." },
      { send: DOWN, capture: "choice-moved", note: "Selection moved down one row." },
      { send: `2${ENTER}`, capture: "enum", note: "Enum condition with typed input." },
      { send: `steady${ENTER}` },
      { send: "y" },
      { send: "y", capture: "second-choice", note: "A spoken line, then a choice." },
      {
        send: `1${ENTER}`,
        capture: "run-of-lines",
        note: "Several lines in a row, then a choice.",
      },
      { send: "?", capture: "help", note: "Help overlay." },
    ],
  },
  {
    id: "play-tui-narrow",
    title: "recite play, TUI at 60 columns",
    ...V1_PACK,
    args: ["play", "--ui", "tui"],
    cols: 60,
    rows: 24,
    variants: ["dark", "no-color"],
    steps: [
      { send: ENTER },
      { send: "n" },
      { send: "y", capture: "choice", note: "Choices wrap beside their IDs." },
    ],
  },
  {
    id: "play-record-plain",
    title: "recite play --record, plain, over a complete fixture",
    ...V1_PACK,
    args: ["play", "--ui", "plain", "--record", "runtime-fixture.toml"],
    cols: 80,
    rows: 40,
    variants: ["dark", "no-color"],
    steps: [{ capture: "replayed", note: "Every answer taken from the fixture, at END." }],
  },
  {
    id: "play-record-tui",
    title: "recite play --record, TUI, over a complete fixture",
    ...V1_PACK,
    args: ["play", "--ui", "tui", "--record", "runtime-fixture.toml"],
    cols: 80,
    rows: 30,
    variants: ["dark", "no-color"],
    steps: [{ capture: "replayed", note: "Every answer taken from the fixture, at END." }],
  },
  {
    id: "validate-errors",
    title: "recite validate with diagnostics",
    fixture: "fixtures/recite/invalid",
    args: ["validate", "parser_recoverable_malformed.recite"],
    cols: 100,
    rows: 20,
    variants: ["dark", "light", "no-color"],
    expectExit: true,
    steps: [{ capture: "diagnostics" }],
  },
];
