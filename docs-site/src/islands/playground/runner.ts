// Running the scene: one worker, the request it's answering, and what the scene has shown.
import { useEffect, useRef, useState } from "preact/hooks";
import { usePageHide } from "../hooks.ts";
import type { PlaygroundText } from "../../client/messages.ts";
import { present, type Control, type Entry } from "../../client/present.ts";
import type {
  Command,
  ConditionControl,
  ConditionValues,
  Request,
  Response,
} from "../../client/protocol.ts";

// The host's MAX_FILE_BYTES, in recite-playground; the page checks first, as it opens a file
// before any module runs, and to say so in its own words.
export const sizeLimit = 65_536;
// A looping dialogue can emit indefinitely; this is a view, not a save log.
const transcriptLimit = 100;
const stepDeadline = 15_000;

export interface Row {
  key: number;
  entry: Entry;
}

/** Where the run stands between the worker and the reader. */
type Phase =
  /** Nothing is in flight and no prompt waits. */
  | { kind: "idle" }
  /** A step is in flight, carrying the condition values it was sent with. */
  | { kind: "stepping"; conditionValues: ConditionValues }
  /** A prompt waits for a reply, so a changed condition re-checks it. */
  | { kind: "choosing" };

/** The worker running a scene, and the request it is answering. */
interface Execution {
  worker: Worker | undefined;
  timer: ReturnType<typeof setTimeout> | undefined;
  /** Fences stale results: each request, and each abandoned one, takes the next number. */
  generation: number;
  phase: Phase;
  rows: number;
}

const tooLarge = (value: string) =>
  value.length > sizeLimit || new TextEncoder().encode(value).length > sizeLimit;

export function useRunner(
  text: PlaygroundText,
  initialStatus: string,
  initialValues: Record<string, string>,
) {
  const [status, setStatus] = useState(initialStatus);
  const [rows, setRows] = useState<Row[]>([]);
  const [controls, setControls] = useState<Control[]>([]);
  const [busy, setBusy] = useState(false);
  const [conditions, setConditions] = useState<ConditionControl[]>([]);
  const [conditionValues, setConditionValues] = useState<ConditionValues>({});
  // The scene's text values, as the example or the last run names them, and what they read as.
  const [fields, setFields] = useState(Object.keys(initialValues));
  const [values, setValues] = useState(initialValues);
  // Counts the scene's outputs, so focus moves to the next control after each one.
  const [outputs, setOutputs] = useState(0);
  const execution = useRef<Execution>({
    worker: undefined,
    timer: undefined,
    generation: 0,
    phase: { kind: "idle" },
    rows: 0,
  });
  // Requests carry the condition and text values of the latest render, even from a step's callback.
  const latest = useRef({ conditionValues, values });
  latest.current = { conditionValues, values };

  // One worker serves every run, so the WASM module is instantiated once per worker. It is
  // discarded only when it can't be trusted or interrupted: Stop, a timeout, an error or trap, or
  // a request still in flight when the run is abandoned. The language server has its own worker,
  // so none of this touches the editors.
  const discardWorker = () => {
    execution.current.worker?.terminate();
    execution.current.worker = undefined;
  };
  const enter = (phase: Phase) => {
    execution.current.phase = phase;
    setBusy(phase.kind === "stepping");
  };
  const settle = () => {
    execution.current.generation += 1;
    clearTimeout(execution.current.timer);
    enter({ kind: "idle" });
    setControls([]);
  };
  /** Abandon the current run, as an edit does. */
  const invalidate = () => {
    if (execution.current.phase.kind === "stepping") discardWorker();
    settle();
  };
  const fail = (message: string) => {
    discardWorker();
    settle();
    setStatus(message);
  };
  const append = (entries: Entry[]) =>
    setRows((shown) =>
      [...shown, ...entries.map((entry) => ({ key: execution.current.rows++, entry }))].slice(
        -transcriptLimit,
      ),
    );

  function send(command: Command) {
    const state = execution.current;
    const worker = state.worker;
    if (state.phase.kind === "stepping" || !worker) return;
    const { conditionValues: sent, values: given } = latest.current;
    enter({ kind: "stepping", conditionValues: sent });
    // A re-check leaves the transcript and the reader's place alone, so it announces only its result.
    if (command.kind !== "recheck") setStatus(text.loading);
    const id = ++state.generation;
    const isCurrent = () => state.worker === worker && state.generation === id;
    const deadline = () => {
      clearTimeout(state.timer);
      state.timer = setTimeout(() => {
        if (isCurrent()) fail(text.timeout);
      }, stepDeadline);
    };
    deadline();
    worker.onmessage = ({ data }: MessageEvent<Response>) => {
      if (!isCurrent() || data.id !== id) return;
      if (data.kind === "executing") {
        deadline();
        return;
      }
      clearTimeout(state.timer);
      if (data.kind === "error" || data.kind === "trap") {
        fail(data.kind === "trap" ? text.resourceLimit : data.message);
        return;
      }
      if (data.kind === "started") {
        setConditions(data.conditions);
        setFields(data.values);
      }
      const shown = present(data.output, text);
      const waiting = data.output.kind === "prompt";
      enter(waiting ? { kind: "choosing" } : { kind: "idle" });
      setControls(shown.controls);
      if (command.kind === "recheck") {
        setStatus(text.rechecked);
      } else {
        append(shown.entries);
        setStatus(shown.status);
        setOutputs((count) => count + 1);
      }
      // A condition changed while this step ran, so the prompt it reached re-checks with the new values.
      if (waiting && latest.current.conditionValues !== sent) send({ kind: "recheck" });
    };
    worker.onerror = () => {
      if (isCurrent()) fail(text.failed);
    };
    worker.postMessage({ id, command, conditions: sent, values: given } satisfies Request);
  }

  // A changed condition applies to the prompt on screen, as a game re-checks after its state changes.
  // A step in flight looks for changed conditions itself when it ends.
  useEffect(() => {
    if (execution.current.phase.kind === "choosing") send({ kind: "recheck" });
  }, [conditionValues]);

  /** Start the scene afresh from the current files. */
  function run(scene: string, schema: string, module: WebAssembly.Module) {
    invalidate();
    setRows([]);
    if (tooLarge(scene) || tooLarge(schema)) {
      fail(text.tooLarge);
      return;
    }
    try {
      execution.current.worker ??= new Worker(new URL("../../client/worker.ts", import.meta.url), {
        type: "module",
      });
      send({ kind: "run", scene, schema, module });
    } catch {
      fail(text.failed);
    }
  }

  /** Clear the scene after the files change under it, and, given them, restore its values. */
  function reset(message: string, given?: Record<string, string>) {
    invalidate();
    setRows([]);
    setStatus(message);
    if (given) setValues(given);
  }

  /** Start over on another project, whose condition and text values are its own. */
  function open(message: string, given: Record<string, string>) {
    reset(message, given);
    setConditions([]);
    setFields(Object.keys(given));
  }

  function stop() {
    discardWorker();
    settle();
    setStatus(text.stopped);
  }

  usePageHide(() => {
    discardWorker();
    settle();
  });

  return {
    status,
    setStatus,
    rows,
    controls,
    busy,
    conditions,
    conditionValues,
    fields,
    values,
    outputs,
    setCondition: (name: string, value: boolean | number) =>
      setConditionValues((given) => ({ ...given, [name]: value })),
    fill: (name: string, value: string) => setValues((given) => ({ ...given, [name]: value })),
    send,
    run,
    reset,
    open,
    stop,
    invalidate,
    fail,
    /** The run a pending file read must still belong to when it finishes. */
    generation: () => execution.current.generation,
  };
}

export type Runner = ReturnType<typeof useRunner>;
