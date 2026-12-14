import { defineConfig } from "oxfmt";
import base from "../oxfmt.config.mts";

export default defineConfig({
  ...base,
  ignorePatterns: [
    ...(base.ignorePatterns ?? []),
    ".browser-artifacts/**",
    ".astro/**",
    "src/client/generated/**",
  ],
});
