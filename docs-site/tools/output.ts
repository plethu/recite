import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import type { AstroIntegration } from "astro";
import { createIndex, close } from "pagefind";
import { writeLoadSize } from "./load-size.ts";
import { redirects } from "./redirects.ts";

/** Adds what needs the finished build: the Load button's size, Cloudflare Pages' redirect rules
 * and the Pagefind index. */
export function siteOutput(): AstroIntegration {
  return {
    name: "recite-site-output",
    hooks: {
      "astro:build:done": async ({ dir }) => {
        const directory = fileURLToPath(dir);
        await writeLoadSize(directory);
        const rules = Object.entries(redirects).map(([from, to]) => `${from} ${to} 301\n`);
        await writeFile(new URL("_redirects", dir), rules.join(""));
        await indexDocumentation(directory);
      },
    },
  };
}

async function indexDocumentation(directory: string) {
  const { index, errors } = await createIndex({
    excludeSelectors: ["[data-pagefind-ignore]"],
    includeCharacters: "-_:",
  });
  if (!index) throw new Error(errors.join("\n"));
  try {
    checkErrors((await index.addDirectory({ path: directory })).errors);
    checkErrors((await index.writeFiles({ outputPath: `${directory}/pagefind` })).errors);
  } finally {
    await index.deleteIndex();
    await close();
  }
}

function checkErrors(errors: string[]) {
  if (errors.length) throw new Error(errors.join("\n"));
}
