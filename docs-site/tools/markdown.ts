import { unified, type RehypePlugin } from "@astrojs/markdown-remark";
import type { Element, ElementContent, Root } from "hast";
import { SKIP, visit } from "unist-util-visit";
import { bundledLanguages, createCssVariablesTheme, createHighlighter } from "shiki";
import reciteGrammar from "../../editors/vscode/syntaxes/recite.tmLanguage.json";

declare module "hast" {
  interface ElementData {
    /** A fence's info string after its language, which remark-rehype keeps on `code`. */
    meta?: string | null;
  }
}

// Code takes its colours from theme tokens, so one highlighted block serves both themes.
const theme = createCssVariablesTheme({ variablePrefix: "--recite-code-" });
let highlighter: ReturnType<typeof createHighlighter> | undefined;

function shiki() {
  highlighter ??= createHighlighter({
    themes: [theme],
    langs: [{ ...reciteGrammar, name: "recite" }],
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
  const [highlighted] = instance.codeToHast(source, { lang: language, theme: theme.name! })
    .children as Element[];
  const title = /(?:^|\s)title="([^"]+)"/.exec(meta)?.[1];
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
