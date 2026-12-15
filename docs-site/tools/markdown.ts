import { unified, type RehypePlugin } from "@astrojs/markdown-remark";
import type { Element, ElementContent, Root } from "hast";
import { SKIP, visit } from "unist-util-visit";
import { bundledLanguages, createHighlighter, type ShikiTransformer } from "shiki";
import { codeTheme, hangColumns, recite, tabSize } from "../src/client/code-theme.ts";

declare module "hast" {
  interface ElementData {
    /** A fence's info string after its language, which remark-rehype keeps on `code`. */
    meta?: string | null;
  }
}

// Code takes its colours from theme tokens, so one highlighted block serves both themes.
const theme = codeTheme;
let highlighter: ReturnType<typeof createHighlighter> | undefined;

function shiki() {
  highlighter ??= createHighlighter({
    themes: [theme],
    langs: [recite],
  });
  return highlighter;
}

/**
 * Highlights fenced code with Recite's own grammar, captions a fence that names its file
 * (```toml title="runtime-fixture.toml"), and lets keyboard users reach wide tables, which scroll
 * inside the sheet.
 */
const rehypeRecite: RehypePlugin = () => async (tree: Root) => {
  const blocks: { pre: Element; parent: Root | Element; index: number }[] = [];
  visit(tree, "element", (node, index, parent) => {
    if (node.tagName === "table") node.properties.tabIndex = 0;
    if (node.tagName === "pre" && parent && index !== undefined) {
      blocks.push({ pre: node, parent, index });
      return SKIP;
    }
    return undefined;
  });
  for (const { pre, parent, index } of blocks) {
    parent.children[index] = await highlight(pre);
  }
};

async function highlight(pre: Element): Promise<ElementContent> {
  const code = pre.children.find((child) => child.type === "element" && child.tagName === "code");
  if (code?.type !== "element") return pre;
  const language = languageOf(code) ?? "text";
  const meta = code.data?.meta ?? "";
  const source = code.children.map((child) => (child.type === "text" ? child.value : "")).join("");
  const instance = await shiki();
  if (language !== "text" && !instance.getLoadedLanguages().includes(language)) {
    if (!(language in bundledLanguages))
      throw new Error(`Unknown fenced code language: ${language}`);
    await instance.loadLanguage(bundledLanguages[language as keyof typeof bundledLanguages]);
  }
  const title = /(?:^|\s)title="([^"]+)"/.exec(meta)?.[1];
  const [highlighted] = instance.codeToHast(source, {
    lang: language,
    theme: theme.name!,
    transformers: title ? [editorLayout(source.split("\n"))] : [],
  }).children as Element[];
  if (!highlighted || !title) return highlighted ?? pre;
  return {
    type: "element",
    tagName: "figure",
    properties: { className: ["source"] },
    children: [
      {
        type: "element",
        tagName: "figcaption",
        properties: {},
        children: [{ type: "text", value: title }],
      },
      highlighted,
    ],
  };
}

/**
 * A named file reads as the playground's editor shows it: with its tab size, and each line
 * carrying its hang, so a well that wraps them can continue each under its text.
 */
function editorLayout(lines: string[]): ShikiTransformer {
  return {
    pre(node) {
      node.properties.style = `${node.properties.style ?? ""};tab-size:${tabSize}`;
    },
    line(node, number) {
      const columns = hangColumns(lines[number - 1] ?? "");
      if (columns > 0) node.properties.style = `--indent: ${columns}ch`;
    },
  };
}

function languageOf(code: Element) {
  const classes = code.properties.className;
  if (!Array.isArray(classes)) return undefined;
  for (const name of classes) {
    if (typeof name === "string" && name.startsWith("language-")) return name.slice(9);
  }
  return undefined;
}

/** The site's Markdown processor. Typography stays as written: smart quotes would change what
 * readers copy from examples. */
export const markdown = unified({ rehypePlugins: [rehypeRecite], smartypants: false });

let renderer: ReturnType<typeof markdown.createRenderer> | undefined;

/** A whole file set as the manual sets code: highlighted, and captioned with its name. */
export async function sourceFigure(name: string, language: string, source: string) {
  renderer ??= markdown.createRenderer({ syntaxHighlight: false });
  // A fence longer than any backtick run in the file, so the file can't close it.
  const longest = Math.max(0, ...(source.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(Math.max(3, longest + 1));
  // A fenced block always ends its code with a newline, so the file's own last one is dropped.
  const body = source.endsWith("\n") ? source.slice(0, -1) : source;
  const { code } = await (
    await renderer
  ).render(`${fence}${language} title="${name}"\n${body}\n${fence}\n`);
  return code;
}
