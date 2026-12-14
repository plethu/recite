import assert from "node:assert/strict";
import { test } from "bun:test";
import { markdown } from "../tools/markdown.ts";

// Astro hands its own highlighting setting to the processor; the site turns it off.
const renderer = await markdown.createRenderer({ syntaxHighlight: false });
const render = (source: string) => renderer.render(source);

test("headings keep GitHub-style fragments, also for punctuation and repeats", async () => {
  const { metadata } = await render("## `recite --help`\n\n## `recite --help`\n");
  assert.deepEqual(
    metadata.headings.map(({ slug, depth }) => [slug, depth]),
    [
      ["recite---help", 2],
      ["recite---help-1", 2],
    ],
  );
});

test("HTML for language metadata passes through, and quotes stay as written", async () => {
  const { code } = await render('<div lang="ja">送信機</div>\n\nSay "hello" and it\'s done.\n');
  assert.match(code, /<div lang="ja">送信機<\/div>/);
  assert.match(code, /Say "hello" and it's done\./);
});

test("code and tables scroll with a keyboard, and code takes theme tokens", async () => {
  const { code } = await render("```bash\nrecite --help\n```\n\n| A | B |\n| - | - |\n| x | y |\n");
  assert.match(code, /<pre class="shiki css-variables" [^>]*tabindex="0"/);
  assert.match(code, /<table tabindex="0">/);
  assert.match(code, /--recite-code-/);
});

test("Recite source is highlighted with its own grammar", async () => {
  const { code } = await render("```recite\n:: start default\n-> END\n```\n");
  assert.match(code, /--recite-code-token-keyword/);
});

test("fences inside lists and quotes are highlighted too", async () => {
  const { code } = await render(
    "~~~bash\nrecite --help\n~~~\n\n1. Run this:\n\n   ```rust\n   fn main() {}\n   ```\n\n> ```json\n> {}\n> ```\n",
  );
  assert.equal(code.match(/<pre class="shiki/g)?.length, 3);
});

test("a fence that names its file gets an escaped caption and keeps its source", async () => {
  const { code } = await render(
    '```toml title="runtime-<fixture>.toml"\n[dialogue]\nlocale = "en-US"\n```\n\n```toml\nplain = 1\n```\n',
  );
  assert.match(
    code,
    /<figure class="source"><figcaption>runtime-&#x3C;fixture>\.toml<\/figcaption><pre class="shiki/,
  );
  assert.equal(code.match(/<figure/g)?.length, 1);
  assert.match(code, /locale/);
});

test("a fence in an unknown language fails the build", async () => {
  await assert.rejects(
    render("```klingon\nqapla'\n```\n"),
    /Unknown fenced code language: klingon/,
  );
});
