import { defineConfig } from "oxlint";
import base from "../../oxlint.config.mts";

// Capture runs under Bun and part of it is evaluated in the page Chromium draws.
export default defineConfig({
  ...base,
  globals: { Bun: "readonly", document: "readonly" },
});
