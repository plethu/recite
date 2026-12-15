// Recite's WebAssembly, fetched and compiled once a page; both workers instantiate this module.
import binaryUrl from "./generated/recite_playground_bg.wasm?url";

let compiled: Promise<WebAssembly.Module> | undefined;

export function reciteModule(): Promise<WebAssembly.Module> {
  compiled ??= compile().catch((error: unknown) => {
    compiled = undefined;
    throw error;
  });
  return compiled;
}

async function compile() {
  const response = await fetch(binaryUrl);
  if (!response.ok) throw new Error(`Recite's module didn't download: ${response.status}`);
  // Streaming compilation needs the server to label the file as WebAssembly.
  if (response.headers.get("Content-Type") === "application/wasm") {
    return WebAssembly.compileStreaming(response);
  }
  return WebAssembly.compile(await response.arrayBuffer());
}
