import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

import init, * as recite from "@plethu/recite-runtime";
import { expected, play } from "./play.js";

test("plays a scene in Node", async () => {
  // Node's fetch can't read file: URLs, so Node hosts pass the WebAssembly's bytes.
  const wasm = new URL(import.meta.resolve("@plethu/recite-runtime/runtime.wasm"));
  await init({ module_or_path: await readFile(wasm) });
  const scene = await readFile(new URL("../test-assets/runtime_surface.recitec", import.meta.url));
  assert.deepEqual(play(recite, scene), expected);
});
