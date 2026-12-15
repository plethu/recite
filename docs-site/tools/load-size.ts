// The Load button names what it downloads. Pages render before their scripts are final, so the
// label carries this marker until the built files can be measured.
import { readFile, readdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { gzipSync } from "node:zlib";

export const loadSizeMarker = "RECITE_LOAD_SIZE";

// A built chunk names another as a relative import or by its served path.
const reference = /["'`](?:\.\/|\/_astro\/)([\w.-]+\.(?:js|wasm))["'`]/g;
const staticImport = /(?:from|import)\s*["'`]\.\/([\w.-]+\.js)["'`]/g;

// Generated code also quotes names that aren't files, such as the module's import namespace.
async function closure(assets: string, built: Set<string>, entry: string, pattern: RegExp) {
  const found = new Set([entry]);
  for (const file of found) {
    if (!file.endsWith(".js")) continue;
    const source = await readFile(join(assets, file), "utf8");
    for (const [, name] of source.matchAll(pattern)) if (name && built.has(name)) found.add(name);
  }
  return found;
}

/**
 * Write into the landing page what Load downloads, as plain gzip measures it: everything the
 * playground's island can fetch, less what the page already loaded to hydrate it.
 */
export async function writeLoadSize(directory: string) {
  const assets = join(directory, "_astro");
  const built = new Set(await readdir(assets));
  const island = [...built].find((name) => /^Playground\.[\w-]+\.js$/.test(name));
  if (!island) throw new Error("The playground's island script is missing from the build.");
  const hydrated = await closure(assets, built, island, staticImport);
  let bytes = 0;
  for (const file of await closure(assets, built, island, reference)) {
    if (!hydrated.has(file)) bytes += gzipSync(await readFile(join(assets, file))).length;
  }
  const size = new Intl.NumberFormat("en", {
    style: "unit",
    unit: "megabyte",
    maximumFractionDigits: 1,
    roundingMode: "ceil",
  }).format(bytes / 1_000_000);
  const page = join(directory, "index.html");
  const html = await readFile(page, "utf8");
  if (!html.includes(loadSizeMarker)) throw new Error("The landing page has no Load size to fill.");
  await writeFile(page, html.replaceAll(loadSizeMarker, size));
}
