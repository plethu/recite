import { expect, test } from "bun:test";
import { readFile } from "node:fs/promises";
import { brotliCompressSync, constants } from "node:zlib";

// The measured size plus 10%, as for the release binaries. Raise a ceiling only with the
// measurement that justifies it, in the pull request that needs it.
const RAW_CEILING = 1_642_546;
const BROTLI_CEILING = 268_254;

test("the WebAssembly stays within its download budget", async () => {
  const wasm = await readFile(new URL("./dist/recite_wasm_bg.wasm", import.meta.url));
  const compressed = brotliCompressSync(wasm, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } });
  console.log(
    `recite_wasm_bg.wasm: ${wasm.byteLength} bytes, ${compressed.byteLength} with Brotli`,
  );
  expect(wasm.byteLength).toBeLessThanOrEqual(RAW_CEILING);
  expect(compressed.byteLength).toBeLessThanOrEqual(BROTLI_CEILING);
});
