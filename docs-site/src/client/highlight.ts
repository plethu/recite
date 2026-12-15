// Highlighting with the grammar and theme the page's code blocks use, so a file looks the same in
// its editor as it did prerendered.
import { RangeSetBuilder, StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, type DecorationSet } from "@codemirror/view";
import { createHighlighterCore, type HighlighterCore } from "shiki/core";
import { createJavaScriptRegexEngine } from "shiki/engine/javascript";
import toml from "shiki/langs/toml.mjs";
import { codeTheme, recite } from "./code-theme.ts";

export type CodeLanguage = "recite" | "toml";

let highlighter: Promise<HighlighterCore> | undefined;

const shiki = () =>
  (highlighter ??= createHighlighterCore({
    themes: [codeTheme],
    langs: [recite, toml],
    engine: createJavaScriptRegexEngine(),
  }));

const replaceColours = StateEffect.define<DecorationSet>();

const colours = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, transaction) {
    for (const effect of transaction.effects) if (effect.is(replaceColours)) return effect.value;
    return marks.map(transaction.changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

// Shiki's font style flags.
const italic = 1;
const bold = 2;
const underline = 4;

const marks = new Map<string, Decoration>();

function mark(colour: string | undefined, fontStyle: number) {
  const key = `${colour}|${fontStyle}`;
  let found = marks.get(key);
  if (!found) {
    const style = [
      colour && `color: ${colour}`,
      fontStyle & italic && "font-style: italic",
      fontStyle & bold && "font-weight: bold",
      fontStyle & underline && "text-decoration: underline",
    ].filter(Boolean);
    found = Decoration.mark({ attributes: { style: style.join("; ") } });
    marks.set(key, found);
  }
  return found;
}

function colour(instance: HighlighterCore, text: string, language: CodeLanguage): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const line of instance.codeToTokensBase(text, { lang: language, theme: codeTheme.name! })) {
    for (const { offset, content, color, fontStyle } of line) {
      if (color || fontStyle)
        builder.add(offset, offset + content.length, mark(color, fontStyle ?? 0));
    }
  }
  return builder.finish();
}

/** Colours the editor's text as `language`, again after each change. */
export function highlight(language: CodeLanguage): Extension {
  const painter = ViewPlugin.fromClass(
    class {
      #frame = 0;
      readonly view: EditorView;

      constructor(view: EditorView) {
        this.view = view;
        this.#schedule();
      }

      update(update: { docChanged: boolean }) {
        if (update.docChanged) this.#schedule();
      }

      destroy() {
        cancelAnimationFrame(this.#frame);
      }

      // Colouring waits for the next frame, so typing never waits on it; until then the old
      // colours follow the edit.
      #schedule() {
        cancelAnimationFrame(this.#frame);
        this.#frame = requestAnimationFrame(() => void this.#paint());
      }

      async #paint() {
        const doc = this.view.state.doc;
        const instance = await shiki();
        if (this.view.state.doc !== doc) return;
        this.view.dispatch({
          effects: replaceColours.of(colour(instance, doc.toString(), language)),
        });
      }
    },
  );
  return [colours, painter];
}
