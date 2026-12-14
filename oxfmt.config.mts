import { defineConfig } from "oxfmt";

export default defineConfig({
  printWidth: 100,
  tabWidth: 2,
  singleQuote: false,
  semi: true,
  endOfLine: "lf",
  // Generated declarations are checked byte for byte against their Rust source.
  ignorePatterns: [
    "**/node_modules/**",
    "**/target/**",
    "**/dist/**",
    "crates/recite-wasm/types/**",
  ],
});
