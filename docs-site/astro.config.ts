import { defineConfig } from "astro/config";
import preact from "@astrojs/preact";
import sitemap from "@astrojs/sitemap";
import type { Targets } from "lightningcss";
import { markdown } from "./tools/markdown.ts";
import { siteOutput } from "./tools/output.ts";
import { redirects } from "./tools/redirects.ts";

function browserVersion(major: number, minor = 0) {
  return (major << 16) | (minor << 8);
}

// The oldest browsers the site supports, with native layers, nesting and range media queries.
const browsers = {
  chrome: browserVersion(111),
  edge: browserVersion(111),
  firefox: browserVersion(114),
  safari: browserVersion(16, 4),
} satisfies Targets;

export default defineConfig({
  site: process.env.SITE_URL ?? "http://localhost:4173",
  trailingSlash: "always",
  redirects,
  server: { host: "127.0.0.1", port: 4321 },
  devToolbar: { enabled: false },
  // A link the reader rests the pointer on, or focuses, is fetched ahead of the click.
  prefetch: { prefetchAll: true, defaultStrategy: "hover" },
  integrations: [preact(), sitemap(), siteOutput()],
  // The processor highlights code itself, with Recite's grammar.
  markdown: { processor: markdown, syntaxHighlight: false },
  vite: {
    css: { transformer: "lightningcss", lightningcss: { targets: browsers } },
    build: {
      cssMinify: "lightningcss",
      target: ["chrome111", "edge111", "firefox114", "safari16.4"],
      // The playground's WebAssembly keeps its own immutable URL.
      assetsInlineLimit: 0,
      // Every page runs the shared code; one chunk of it compresses better than many small ones.
      rolldownOptions: {
        output: { codeSplitting: { groups: [{ name: "shared", minShareCount: 2 }] } },
      },
      // Shared code is already loaded when a later import needs it, so Vite's preload helper
      // would only add bytes.
      modulePreload: false,
    },
  },
});
