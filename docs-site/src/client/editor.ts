// One file's code editor. Language features come from the client's plugin; everything else here is
// the editing surface and its highlighting.
import { autocompletion, closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { lintKeymap } from "@codemirror/lint";
import type { LSPClient } from "@codemirror/lsp-client";
import { Compartment, EditorState, RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { hangColumns, tabSize } from "./code-theme.ts";
import { highlight, type CodeLanguage } from "./highlight.ts";

// CodeMirror's own styles aren't in a cascade layer, so they outrank the site's layered CSS; its
// theme carries the site's tokens instead. A source well, as the page's code blocks are: inset
// paper closed by an ink rule, measured to match the prerendered file it replaces.
const theme = EditorView.theme({
  "&": {
    blockSize: "var(--well-block-size)",
    background: "var(--color-inset)",
    color: "var(--color-ink)",
    borderBlockEnd: "1px solid var(--color-ink)",
    borderStartEndRadius: "var(--radius-control)",
    fontSize: "var(--well-font-size)",
  },
  // Focus thickens the well's own ink rule in plum, so no ring cuts the well from its tab.
  "&.cm-focused": {
    outline: "none",
    borderBlockEndColor: "var(--color-plum)",
    boxShadow: "inset 0 -2px 0 var(--color-plum)",
  },
  ".cm-scroller": { fontFamily: "var(--font-code)", lineHeight: "var(--well-line-height)" },
  ".cm-content": { caretColor: "var(--color-ink)", paddingBlock: "var(--well-pad-block)" },
  // The prerendered block's end padding, on each line so a marked line still runs to the edge.
  ".cm-line": { padding: "0 var(--well-pad-inline) 0 0" },
  ".cm-cursor": { borderInlineStartColor: "var(--color-ink)" },
  ".cm-gutters": {
    background: "transparent",
    color: "var(--recite-code-line-number)",
    border: "0",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    minInlineSize: "var(--line-number-width)",
    padding: "0 var(--gutter-gap) 0 0",
    boxSizing: "content-box",
  },
  // Only an editor in use marks its line, so an idle one reads as the prerendered file did.
  ".cm-activeLine, .cm-activeLineGutter": { background: "transparent" },
  "&.cm-focused .cm-activeLine, &.cm-focused .cm-activeLineGutter": {
    background: "var(--tint-well)",
  },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
    background: "var(--tint-hover)",
  },
  // Tooltips are the site's slips: floating paper, an ink edge and a hard stock offset.
  ".cm-tooltip": {
    background: "var(--color-floating)",
    color: "var(--color-ink)",
    border: "1px solid var(--color-ink)",
    boxShadow: "var(--offset-stock) var(--offset-stock) 0 var(--color-stock)",
    fontFamily: "var(--font-reading)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": { fontFamily: "var(--font-code)" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": {
    background: "var(--color-plum)",
    color: "var(--color-on-plum)",
  },
  ".cm-completionDetail": {
    marginInlineStart: "1ch",
    color: "var(--color-muted)",
    fontStyle: "normal",
  },
  ".cm-tooltip-autocomplete ul li[aria-selected] .cm-completionDetail": {
    color: "var(--color-on-plum)",
  },
  ".cm-lintRange-error, .cm-lintRange-warning, .cm-lintRange-info, .cm-lintRange-hint": {
    backgroundImage: "none",
    textDecorationLine: "underline",
    textDecorationStyle: "wavy",
    textDecorationThickness: "1.5px",
    textDecorationSkipInk: "none",
    textUnderlineOffset: "0.2em",
  },
  ".cm-lintRange-error": { textDecorationColor: "var(--recite-code-lint-error)" },
  ".cm-lintRange-warning": { textDecorationColor: "var(--color-warning)" },
  ".cm-lintRange-info, .cm-lintRange-hint": { textDecorationColor: "var(--color-plum)" },
  ".cm-lintPoint-error:after": { borderBottomColor: "var(--recite-code-lint-error)" },
  ".cm-lintPoint-warning:after": { borderBottomColor: "var(--color-warning)" },
  ".cm-lintPoint-info:after, .cm-lintPoint-hint:after": { borderBottomColor: "var(--color-plum)" },
  ".cm-diagnostic-error": { borderInlineStartColor: "var(--recite-code-lint-error)" },
  ".cm-diagnostic-warning": { borderInlineStartColor: "var(--color-warning)" },
  ".cm-diagnostic-info, .cm-diagnostic-hint": { borderInlineStartColor: "var(--color-plum)" },
});

const hangs = new Map<number, Decoration>();

function hang(columns: number) {
  let decoration = hangs.get(columns);
  if (!decoration) {
    decoration = Decoration.line({
      attributes: { style: `padding-inline-start: ${columns}ch; text-indent: -${columns}ch` },
    });
    hangs.set(columns, decoration);
  }
  return decoration;
}

function hangVisibleLines(view: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  let previous = -1;
  for (const { from, to } of view.visibleRanges) {
    for (let position = from; position <= to;) {
      const line = view.state.doc.lineAt(position);
      const columns = hangColumns(line.text);
      if (columns > 0 && line.from > previous) builder.add(line.from, line.from, hang(columns));
      previous = line.from;
      position = line.to + 1;
    }
  }
  return builder.finish();
}

/** A wrapped line continues under its own indented text, as the prerendered file's lines do. */
const hangingIndent = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = hangVisibleLines(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) {
        this.decorations = hangVisibleLines(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

export interface EditorOptions {
  parent: HTMLElement;
  text: string;
  label: string;
  language: CodeLanguage;
  onChange: () => void;
}

// The client sends an edit at once when it asks for completions, as typing a word does, but after a
// deletion, a new line or a paste it waits half a second: longer than editors people know wait to
// check. The server answers in about a millisecond, so the pause is the whole wait.
const syncPause = 250;

/** Send the file's edits to the server once typing pauses. */
function syncOnPause(client: LSPClient) {
  return ViewPlugin.define(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    return {
      update(update: ViewUpdate) {
        if (!update.docChanged) return;
        clearTimeout(timer);
        timer = setTimeout(() => client.sync(), syncPause);
      },
      destroy() {
        clearTimeout(timer);
      },
    };
  });
}

export interface FileEditor {
  view: EditorView;
  /** Attach the language server to this file; editing works the same without it. */
  connect(client: LSPClient, uri: string): void;
  /** Detach the language server, keeping the text and its edit history. */
  disconnect(): void;
  replace(text: string): void;
}

export function createEditor({
  parent,
  text,
  label,
  language: languageId,
  onChange,
}: EditorOptions): FileEditor {
  const language = new Compartment();
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightActiveLine(),
        history(),
        drawSelection(),
        theme,
        highlight(languageId),
        closeBrackets(),
        autocompletion({ icons: false }),
        EditorView.lineWrapping,
        EditorState.tabSize.of(tabSize),
        hangingIndent,
        // Tab stays with the page so keyboard users can leave the editor; indentation is typed.
        keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, ...lintKeymap]),
        EditorView.contentAttributes.of({
          // Editable text is focusable already; checkers that look for a tab stop need it said.
          tabindex: "0",
          "aria-label": label,
          spellcheck: "false",
          autocapitalize: "off",
        }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) onChange();
        }),
        language.of([]),
      ],
    }),
  });
  return {
    view,
    connect(client, uri) {
      view.dispatch({
        effects: language.reconfigure([client.plugin(uri, languageId), syncOnPause(client)]),
      });
    },
    disconnect() {
      view.dispatch({ effects: language.reconfigure([]) });
    },
    replace(text) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    },
  };
}
