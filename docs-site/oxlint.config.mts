import { defineConfig } from "oxlint";
import base from "../oxlint.config.mts";

export default defineConfig({
  ...base,
  ignorePatterns: [
    ...(base.ignorePatterns ?? []),
    ".browser-artifacts/**",
    ".astro/**",
    "src/client/generated/**",
  ],
  overrides: [
    ...(base.overrides ?? []),
    { files: ["src/{client,islands}/**/*.{ts,tsx}"], env: { node: false, browser: true } },
    // Component frontmatter runs in the build and sees `Astro`; inline scripts run in the browser.
    { files: ["src/**/*.astro"], env: { browser: true }, globals: { Astro: "readonly" } },
    { files: ["src/client/worker.ts"], env: { node: false, browser: false, worker: true } },
    { files: ["tests/browser/**/*.ts"], env: { node: true, browser: true } },
  ],
});
