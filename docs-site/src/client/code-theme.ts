// The colours for Recite and TOML code: the page's code blocks are highlighted with this theme at
// build time and the playground's editors in the browser, so the two always agree.
import { createCssVariablesTheme } from "shiki/core";
import reciteGrammar from "../../../editors/vscode/syntaxes/recite.tmLanguage.json";

const token = (name: string) => `var(--recite-code-token-${name})`;

const base = createCssVariablesTheme({ variablePrefix: "--recite-code-" });

export const codeTheme = {
  ...base,
  tokenColors: [
    ...(base.tokenColors ?? []),
    // Names the language server can complete stand out from prose and structure.
    {
      scope: [
        "variable.parameter.recite",
        "constant.other.symbol.recite",
        "support.function.recite",
        "variable.other.reference.recite",
        "entity.name.type.recite",
        "variable.other.key.toml",
      ],
      settings: { foreground: token("name") },
    },
    // Line markers and stable IDs are written once and read past.
    {
      scope: [
        "punctuation.definition.line.recite",
        "punctuation.definition.choice.recite",
        "punctuation.definition.effect.recite",
        "punctuation.definition.divert.recite",
        "punctuation.definition.plural.recite",
        "punctuation.definition.stable-id.recite",
        "constant.other.stable-id.recite",
      ],
      settings: { foreground: token("punctuation") },
    },
  ],
};

export const recite = { ...reciteGrammar, name: "recite" };

/** Columns a tab advances, in the editor and in a prerendered file alike. */
export const tabSize = 4;

// A line marker such as `>`, `?`, `::`, `->` or `#`, and the spaces after it.
const marker = /^[>?!#:-]+ +/;

/**
 * Where a wrapped line continues, in columns: under its own text, past its indent and any line
 * marker. A blank line has none.
 */
export function hangColumns(line: string): number {
  let columns = 0;
  for (const [index, character] of [...line].entries()) {
    if (character === " ") columns += 1;
    else if (character === "\t") columns += tabSize - (columns % tabSize);
    else return columns + (marker.exec(line.slice(index))?.[0].length ?? 0);
  }
  return 0;
}
