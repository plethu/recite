// Running the scene: one worker, the request it's answering, and what the scene has shown.
import { useRef, useState } from "preact/hooks";
import { usePageHide } from "../hooks.ts";
import type { PlaygroundText } from "../../client/messages.ts";
import { present, type Control, type Entry } from "../../client/present.ts";
import type { Command, Request, Response } from "../../client/protocol.ts";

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

/** The worker running a scene, and the request it is answering. */
interface Execution {
  worker: Worker | undefined;
  timer: ReturnType<typeof setTimeout> | undefined;
  /** Fences stale results: each request, and each abandoned one, takes the next number. */
  generation: number;
  busy: boolean;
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
  const [conditions, setConditions] = useState<string[]>([]);
  const [answers, setAnswers] = useState<Record<string, boolean>>({});
  // The scene's text values, as the example or the last run names them, and what they read as.
  const [fields, setFields] = useState(Object.keys(initialValues));
  const [values, setValues] = useState(initialValues);
  // Counts the scene's outputs, so focus moves to the next control after each one.
  const [outputs, setOutputs] = useState(0);
  const execution = useRef<Execution>({
    worker: undefined,
    timer: undefined,
    generation: 0,
    busy: false,
    rows: 0,
  });

  // One worker serves every run, so the WASM module is instantiated once per worker. It is
  // discarded only when it can't be trusted or interrupted: Stop, a timeout, an error or trap, or
  // a request still in flight when the run is abandoned. The language server has its own worker,
  // so none of this touches the editors.
  const discardWorker = () => {
    execution.current.worker?.terminate();
    execution.current.worker = undefined;
  };
  const markBusy = (value: boolean) => {
    execution.current.busy = value;
    setBusy(value);
  };
  const settle = () => {
    execution.current.generation += 1;
    clearTimeout(execution.current.timer);
    markBusy(false);
    setControls([]);
  };
  /** Abandon the current run, as an edit does. */
  const invalidate = () => {
    if (execution.current.busy) discardWorker();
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
    if (state.busy || !worker) return;
    markBusy(true);
    setStatus(text.loading);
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
      markBusy(false);
      if (data.kind === "error" || data.kind === "trap") {
        fail(data.kind === "trap" ? text.resourceLimit : data.message);
        return;
      }
      if (data.kind === "started") {
        setConditions(data.conditions);
        setFields(data.values);
      }
      const shown = present(data.output, text);
      append(shown.entries);
      setControls(shown.controls);
      setStatus(shown.status);
      setOutputs((count) => count + 1);
    };
    worker.onerror = () => {
      if (isCurrent()) fail(text.failed);
    };
    worker.postMessage({ id, command, conditions: answers, values } satisfies Request);
  }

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

  /** Start over on another project, whose answers and values are its own. */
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
    answers,
    fields,
    values,
    outputs,
    answer: (name: string, value: boolean) => setAnswers((given) => ({ ...given, [name]: value })),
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
