import init, { LanguageSession } from "./generated/recite_playground.js";
import type { LanguageReply } from "./language.ts";

// Recite's language server, answering one JSON-RPC message at a time. The first message is the
// compiled module to run it from.
const scope = self as unknown as Pick<Worker, "onmessage" | "postMessage">;
const post = (reply: LanguageReply) => scope.postMessage(reply);

let session: LanguageSession | undefined;

async function start(module: WebAssembly.Module) {
  try {
    await init({ module_or_path: module });
    session = new LanguageSession();
    post({ kind: "ready" });
  } catch {
    post({ kind: "failed" });
  }
}

scope.onmessage = ({ data }: MessageEvent<WebAssembly.Module | string>) => {
  if (data instanceof WebAssembly.Module) {
    void start(data);
    return;
  }
  if (!session) return;
  try {
    for (const message of session.handle(data)) post({ kind: "message", message });
  } catch {
    // A trap leaves the module's memory in an unknown state, so the session can't continue.
    session = undefined;
    post({ kind: "failed" });
  }
};
