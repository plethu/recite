import init, { Playground } from "./generated/recite_playground.js";
import type { Command, ConditionControl, Output, Request, Response } from "./protocol.ts";

// Only the Worker messaging API is used; no DOM or game-side callbacks.
const scope = self as unknown as Pick<Worker, "onmessage" | "postMessage">;
let host: Playground | undefined;
// The page's compiled module is instantiated on the first run and kept for later ones; a failure
// leaves the island to discard this worker.
let loaded: Promise<unknown> | undefined;

// This JSON is produced by the pinned Rust bridge in this same build, not authored source or a
// remote response. Rust tests cover its projection.
const decode = (encoded: string) => JSON.parse(encoded) as Output;

/** The host's next output for a step through the running scene. */
function step(scene: Playground, command: Exclude<Command, { kind: "run" }>): string {
  switch (command.kind) {
    case "advance":
      return scene.advance();
    case "select":
      return scene.select(command.id);
    case "recheck":
      return scene.recheck();
    case "acknowledge":
      return scene.acknowledge();
  }
}

scope.onmessage = async ({ data }: MessageEvent<Request>) => {
  const { id, command, conditions, values } = data;
  let response: Response;
  try {
    if (command.kind === "run") {
      loaded ??= init({ module_or_path: command.module });
      await loaded;
      host?.free();
      host = new Playground();
    }
    if (!host) throw new Error("Run a scene first.");
    scope.postMessage({ id, kind: "executing" } satisfies Response);
    host.set_conditions(JSON.stringify(conditions));
    host.fill(JSON.stringify(values));
    response =
      command.kind === "run"
        ? {
            id,
            kind: "started",
            output: decode(host.run(command.scene, command.schema)),
            conditions: JSON.parse(host.conditions()) as ConditionControl[],
            values: host.values(),
          }
        : { id, kind: "output", output: decode(step(host, command)) };
  } catch (error) {
    response =
      error instanceof WebAssembly.RuntimeError
        ? { id, kind: "trap" }
        : { id, kind: "error", message: String(error) };
  }
  scope.postMessage(response);
};
