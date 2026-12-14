import init, * as recite from "@plethu/recite-runtime";
import { play } from "./play.js";

const result = globalThis.document.getElementById("result");
try {
  // The default path: the WebAssembly is fetched beside the module, as a page loads it.
  await init();
  const response = await fetch("../test-assets/runtime_surface.recitec");
  result.value = JSON.stringify(play(recite, new Uint8Array(await response.arrayBuffer())));
} catch (error) {
  result.value = JSON.stringify({ failed: String(error) });
}
