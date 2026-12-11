import type { Playground } from "./generated/recite_playground.js";
import type { Output, Request, Response } from "./protocol.js";

// Only the Worker messaging API is used; no DOM or game-side callbacks.
const scope = self as unknown as Pick<Worker, "onmessage" | "postMessage">;
let host: Playground | undefined;
// The module is instantiated on the first run and kept for later ones; a failed load leaves the
// controller to discard this worker.
let bindings: Promise<typeof import("./generated/recite_playground.js")> | undefined;

async function load(moduleUrl: string, binaryUrl: string) {
  const loaded: typeof import("./generated/recite_playground.js") = await import(moduleUrl);
  await loaded.default({ module_or_path: binaryUrl });
  return loaded;
}

scope.onmessage = async ({ data }: MessageEvent<Request>) => {
  const { id, command } = data;
  let response: Response;
  try {
    let encoded: string;
    if (command.kind === "run") {
      bindings ??= load(command.moduleUrl, command.binaryUrl);
      const { Playground } = await bindings;
      host?.free();
      host = new Playground();
      scope.postMessage({ id, kind: "executing" } satisfies Response);
      encoded = host.run(command.source);
    } else {
      if (!host) throw new Error("Run a scene first.");
      scope.postMessage({ id, kind: "executing" } satisfies Response);
      switch (command.kind) {
        case "advance":
          encoded = host.advance();
          break;
        case "select":
          encoded = host.select(command.id);
          break;
        case "acknowledge":
          encoded = host.acknowledge();
          break;
      }
    }
    // This JSON is produced by the pinned Rust bridge in this same build, not
    // authored source or a remote response. Rust tests cover its projection.
    response = { id, kind: "output", output: JSON.parse(encoded) as Output };
  } catch (error) {
    response =
      error instanceof WebAssembly.RuntimeError
        ? { id, kind: "trap" }
        : { id, kind: "error", message: String(error) };
  }
  scope.postMessage(response);
};
