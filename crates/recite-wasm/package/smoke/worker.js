import init, * as recite from "@plethu/recite-runtime";
// Workers can't compile WebAssembly from bytes at run time; they import it as a module.
import wasm from "@plethu/recite-runtime/runtime.wasm";
import scene from "./runtime_surface.recitec";
import { expected, play } from "./play.js";

export default {
  async test() {
    await init({ module_or_path: wasm });
    const actual = JSON.stringify(play(recite, new Uint8Array(scene)));
    if (actual !== JSON.stringify(expected)) {
      throw new Error(`workerd played ${actual}`);
    }
  },
};
