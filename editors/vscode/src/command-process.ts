import type { SpawnOptionsWithoutStdio } from "node:child_process";
import type { SpawnProcess, CommandChild } from "./types.ts";
import type { JsonRecord } from "./command-protocol.ts";
import type { FiniteResult } from "./finite-protocol.ts";
import { errorMessage } from "./errors.ts";
type ProcessErrorKind = "spawn" | "stdin" | "process";
interface ProcessOptions {
  command: string;
  args: string[];
  cwd?: string | undefined;
  environment?: NodeJS.ProcessEnv | undefined;
  spawnProcess?: SpawnProcess | undefined;
}
interface CapturedOptions extends ProcessOptions {
  maxStdoutBytes?: number;
  onSpawn?: (child: CommandChild) => void;
}
interface FiniteOptions extends CapturedOptions {
  commandName: string;
  invocationId?: string | undefined;
}
interface StreamOptions extends ProcessOptions {
  invocationId?: string;
  onRecord?: (record: JsonRecord) => void;
  onError?: (error: unknown) => void;
  onClose?: (result: { code: number | null; signal: string | null; failed: boolean }) => void;
}
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { CommandProtocolError, NdjsonRecordParser, protocol } from "./command-protocol.ts";
import { parseFiniteRecords } from "./finite-protocol.ts";

const MAX_STDERR_BYTES = 4 * 1024 * 1024;

class CommandProcessError extends Error {
  declare kind: ProcessErrorKind;

  constructor(kind: ProcessErrorKind, detail?: string, cause?: unknown) {
    super(detail ?? kind, cause === undefined ? undefined : { cause });
    this.name = "ReciteCommandProcessError";
    this.kind = kind;
  }
}

export function makeInvocationId() {
  return randomUUID();
}

/** Run one finite structured command through an argv-only child process. */
export function runFiniteCommand(
  options: FiniteOptions,
): Promise<FiniteResult & { exitCode: number | null; signal: string | null }> {
  return captureCommand(options, "structured").then(({ stdout, code, signal }) => {
    const result = parseFiniteRecords(stdout, options.commandName, options.invocationId, code);
    return { ...result, exitCode: code, signal };
  });
}

export async function runConversionPublication(
  options: Omit<CapturedOptions, "args">,
  workspace: string,
  destination: string,
): Promise<true> {
  const { stdout, stderr, code } = await captureCommand(
    { ...options, args: ["publish-conversion", "--", workspace, destination] },
    "publication",
  );
  if (code !== 0 || stderr.length || stdout.toString() !== "conversion-published\n") {
    const detail = stderr.toString().trim() || "Recite did not confirm conversion publication.";
    throw new CommandProcessError("process", `${destination}\n${detail}`);
  }
  return true;
}

function captureCommand(options: CapturedOptions, kind: "structured" | "publication") {
  const spawnProcess = options.spawnProcess ?? spawn;
  let child: CommandChild;
  try {
    child = spawnProcess(
      options.command,
      options.args,
      spawnOptions(options.cwd, options.environment),
    );
    options.onSpawn?.(child);
  } catch (error) {
    return Promise.reject(processError("spawn", error));
  }
  const stdout: Buffer[] = [];
  let stdoutBytes = 0;
  let stderrBytes = 0;
  const stderr: Buffer[] = [];
  let settled = false;

  return new Promise<{
    stdout: Buffer;
    stderr: Buffer;
    code: number | null;
    signal: string | null;
  }>((resolve, reject) => {
    const fail = (error: unknown) => {
      if (settled) return;
      settled = true;
      terminateChild(child);
      const forceTimer = setTimeout(() => terminateChild(child, { force: true }), 100);
      forceTimer.unref?.();
      reject(error);
    };
    child.stdout.on("data", (chunk: unknown) => {
      if (settled) return;
      const buffer = Buffer.isBuffer(chunk) ? chunk : Buffer.from(String(chunk));
      stdoutBytes += buffer.byteLength;
      if (stdoutBytes > (options.maxStdoutBytes ?? 32 * 1024 * 1024)) {
        fail(protocol("stdout_too_large"));
        return;
      }
      stdout.push(buffer);
    });
    child.stderr.on("data", (chunk: unknown) => {
      if (settled) return;
      const buffer = Buffer.isBuffer(chunk) ? chunk : Buffer.from(String(chunk));
      if (buffer.byteLength === 0) return;
      stderrBytes += buffer.byteLength;
      if (stderrBytes > MAX_STDERR_BYTES) {
        fail(protocol("stderr_too_large"));
      } else if (kind === "structured") {
        fail(protocol("structured_stderr"));
      } else {
        stderr.push(buffer);
      }
    });
    child.stdin?.on?.("error", (error) => fail(processError("stdin", error)));
    child.on("error", (error) => fail(processError("process", error)));
    child.on("close", (code: number | null, signal: string | null) => {
      if (settled) return;
      settled = true;
      resolve({ stdout: Buffer.concat(stdout), stderr: Buffer.concat(stderr), code, signal });
    });
    endStdin(child);
  });
}

/**
 * Start a long-lived structured process. The caller owns protocol state and
 * decides when a valid terminal record has arrived; this seam only owns argv,
 * bounded records, stderr refusal, and child teardown.
 */
export function startStreamingCommand(options: StreamOptions) {
  const spawnProcess = options.spawnProcess ?? spawn;
  let child: CommandChild;
  try {
    child = spawnProcess(
      options.command,
      options.args,
      spawnOptions(options.cwd, options.environment),
    );
  } catch (error) {
    throw processError("spawn", error);
  }
  const parser = new NdjsonRecordParser();
  let stderrBytes = 0;
  let closed = false;
  let failed = false;
  const fail = (error: unknown) => {
    if (failed || closed) return;
    failed = true;
    options.onError?.(error);
    terminateChild(child);
  };
  child.stdout.on("data", (chunk: unknown) => {
    if (failed || closed) return;
    try {
      for (const record of parser.push(Buffer.isBuffer(chunk) ? chunk : String(chunk)))
        options.onRecord?.(record);
    } catch (error) {
      fail(
        error instanceof CommandProtocolError
          ? error
          : protocol("stdout_protocol", errorMessage(error)),
      );
    }
  });
  child.stderr.on("data", (chunk: unknown) => {
    if (failed || closed) return;
    stderrBytes += Buffer.isBuffer(chunk) ? chunk.byteLength : Buffer.byteLength(String(chunk));
    if (stderrBytes > MAX_STDERR_BYTES || stderrBytes > 0) fail(protocol("structured_stderr"));
  });
  child.stdin?.on?.("error", (error) => fail(processError("stdin", error)));
  child.on("error", (error) => fail(processError("process", error)));
  child.on("close", (code: number | null, signal: string | null) => {
    if (closed) return;
    closed = true;
    if (!failed) {
      try {
        parser.finish();
        options.onClose?.({ code, signal, failed: false });
      } catch (error) {
        options.onError?.(error);
        options.onClose?.({ code, signal, failed: true });
      }
    } else {
      options.onClose?.({ code, signal, failed: true });
    }
  });
  return {
    child,
    parser,
    write(value: unknown) {
      if (closed || failed || !child.stdin?.writable) return false;
      try {
        child.stdin.write(`${JSON.stringify(value)}\n`);
        return true;
      } catch (error) {
        fail(processError("stdin", error));
        return false;
      }
    },
    terminate() {
      terminateChild(child);
    },
    forceTerminate() {
      terminateChild(child, { force: true });
    },
  };
}

function spawnOptions(
  cwd: string | undefined,
  environment: NodeJS.ProcessEnv | undefined,
): SpawnOptionsWithoutStdio {
  return {
    cwd: cwd!,
    env: { ...process.env, ...environment },
    shell: false,
    stdio: ["pipe", "pipe", "pipe"],
  };
}

function processError(kind: ProcessErrorKind, error: unknown) {
  return error instanceof CommandProcessError
    ? error
    : new CommandProcessError(kind, errorMessage(error), error);
}

function endStdin(child: CommandChild) {
  try {
    child.stdin?.end?.();
  } catch {
    /* a child may close stdin before startup */
  }
}

function terminateChild(child: CommandChild | undefined, { force = false } = {}) {
  try {
    child?.stdin?.destroy?.();
  } catch {
    /* already closed */
  }
  if (child && (!child.killed || force)) {
    try {
      child.kill?.(force ? "SIGKILL" : "SIGTERM");
    } catch {
      /* already gone */
    }
  }
}
