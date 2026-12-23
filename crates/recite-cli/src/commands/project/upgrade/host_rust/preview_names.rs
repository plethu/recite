//! The preview API's condition answers became results.

use std::collections::BTreeSet;
use std::ops::Range;

use proc_macro2::Delimiter;

use super::imports::{Import, imports};
use super::tokens::Tokens;

const ANSWER: &str = "ConditionAnswer";
const RESULT: &str = "PreviewConditionResult";
const COMMAND: &str = "PreviewCommand";
const SESSION: &str = "PreviewSession";

/// Whether the file has any of the names a rename touches.
pub(super) fn may_use(text: &str) -> bool {
    [ANSWER, RESULT, COMMAND, SESSION, "answer"]
        .iter()
        .any(|name| text.contains(name))
}

/// The renamed types the game also declares under the same name.
pub(super) fn declared(tokens: &Tokens) -> Vec<&'static str> {
    tokens
        .words()
        .filter(|(_, word)| matches!(*word, "enum" | "struct" | "trait" | "type" | "union"))
        .filter_map(|(index, _)| {
            let name = tokens.word(index + 1)?;
            [ANSWER, RESULT, COMMAND, SESSION]
                .into_iter()
                .find(|renamed| *renamed == name)
        })
        .collect()
}

/// The file with the new names, or none when it uses no old one.
pub(super) fn rewrite(
    text: &str,
    tokens: &Tokens,
    declared: &BTreeSet<&'static str>,
) -> Option<String> {
    let mut rewrite = Rewrite {
        tokens,
        imports: imports(text, tokens),
        declared,
        edits: Vec::new(),
    };
    rewrite.plan();
    let mut edits = rewrite.edits;
    if edits.is_empty() {
        return None;
    }
    edits.sort_by_key(|(bytes, _)| bytes.start);
    let mut after = String::with_capacity(text.len());
    let mut copied = 0;
    for (bytes, replacement) in edits {
        after.push_str(&text[copied..bytes.start]);
        after.push_str(&replacement);
        copied = bytes.end;
    }
    after.push_str(&text[copied..]);
    Some(after)
}

struct Rewrite<'a> {
    tokens: &'a Tokens,
    imports: Vec<Import>,
    declared: &'a BTreeSet<&'static str>,
    edits: Vec<(Range<usize>, String)>,
}

impl Rewrite<'_> {
    fn plan(&mut self) {
        let tokens = self.tokens;
        let variants = self.own_variants();
        let repeated = self.repeated_imports();
        let previews = self.uses_preview();
        self.edits.extend(
            repeated
                .iter()
                .map(|(_, bytes)| (bytes.clone(), String::new())),
        );
        for (index, word) in tokens.words() {
            let qualifier = tokens
                .qualifier(index)
                .and_then(|at| Some((at, tokens.word(at)?)));
            match (word, qualifier) {
                (ANSWER, _) => {
                    let kept = variants.contains(&index)
                        || repeated.iter().any(|(token, _)| *token == index)
                        || qualifier.is_some_and(|(_, name)| name.starts_with(char::is_uppercase));
                    if !kept && self.is_recites(ANSWER, index) {
                        self.replace(index, RESULT);
                    }
                }
                ("Answer", Some((at, COMMAND))) if self.is_recites(COMMAND, at) => {
                    self.replace(index, "Resolve");
                    self.rename_field(index + 1);
                }
                ("answer", Some((at, SESSION))) if self.is_recites(SESSION, at) => {
                    self.replace(index, "resolve");
                }
                ("answer", None) if previews && self.is_three_argument_method(index) => {
                    self.replace(index, "resolve");
                }
                ("from_answer", Some((at, RESULT))) if self.is_recites(RESULT, at) => {
                    self.clone_instead(index);
                }
                ("from", Some((at, RESULT)))
                    if tokens.is_mark(index + 2, '&') && self.is_recites(RESULT, at) =>
                {
                    self.clone_instead(index);
                }
                _ => {}
            }
        }
    }

    fn replace(&mut self, index: usize, name: &str) {
        self.edits.push((self.tokens.bytes(index), name.to_owned()));
    }

    /// Whether `name` at `index` is Recite's. A game that declares its own type of that name means
    /// that one, unless the file takes Recite's from the preview module.
    fn is_recites(&self, name: &str, index: usize) -> bool {
        !self.declared.contains(name)
            || self
                .tokens
                .qualifier(index)
                .is_some_and(|at| self.tokens.word(at) == Some("preview"))
            || self.imports.iter().any(|import| import.brings(name))
    }

    fn uses_preview(&self) -> bool {
        self.imports
            .iter()
            .any(|import| import.in_preview().is_some())
            || self.tokens.words().any(|(index, word)| {
                word == "preview"
                    && self
                        .tokens
                        .qualifier(index)
                        .is_some_and(|at| self.tokens.word(at) == Some("recite_runtime"))
            })
    }

    /// Enum variants the game named `ConditionAnswer`.
    fn own_variants(&self) -> BTreeSet<usize> {
        let tokens = self.tokens;
        tokens
            .words()
            .filter(|(_, word)| *word == "enum")
            .filter_map(|(index, _)| {
                let open = (index..tokens.len())
                    .take_while(|index| !tokens.is_mark(*index, ';'))
                    .find(|index| tokens.close(*index, Delimiter::Brace).is_some())?;
                Some((open, tokens.close(open, Delimiter::Brace)?))
            })
            .flat_map(|(open, close)| tokens.parts(open, close))
            .map(|variant| tokens.after_attributes(variant.start))
            .filter(|name| tokens.word(*name) == Some(ANSWER))
            .collect()
    }

    /// Imports of `ConditionAnswer` where the new name is already imported, with the text to
    /// delete for each.
    fn repeated_imports(&self) -> Vec<(usize, Range<usize>)> {
        let tokens = self.tokens;
        let named = |import: &&Import, name: &str| {
            !import.renamed && tokens.word(import.name_index) == Some(name)
        };
        self.imports
            .iter()
            .filter(|import| named(import, ANSWER) && self.is_recites(ANSWER, import.name_index))
            .filter(|import| {
                self.imports
                    .iter()
                    .filter(|other| other.scope_index == import.scope_index)
                    .any(|other| {
                        named(&other, RESULT)
                            || (named(&other, ANSWER) && other.name_index < import.name_index)
                    })
            })
            .map(|import| (import.name_index, import.removal.clone()))
            .collect()
    }

    /// `.answer(request, answer, inputs)`; the tokens don't say what it is called on.
    fn is_three_argument_method(&self, index: usize) -> bool {
        let tokens = self.tokens;
        index
            .checked_sub(1)
            .is_some_and(|dot| tokens.is_mark(dot, '.'))
            && tokens
                .close(index + 1, Delimiter::Parenthesis)
                .is_some_and(|close| tokens.parts(index + 1, close).len() == 3)
    }

    /// `answer` becomes `result` in the braces opened at `open_index`, whether they build the command or
    /// match on it.
    fn rename_field(&mut self, open_index: usize) {
        let tokens = self.tokens;
        let Some(close) = tokens.close(open_index, Delimiter::Brace) else {
            return;
        };
        for field in tokens.parts(open_index, close) {
            let start = tokens.after_attributes(field.start);
            if tokens.word(start) == Some("answer") && tokens.is_mark(start + 1, ':') {
                self.replace(start, "result");
                continue;
            }
            let name = (start..field.end)
                .find(|index| !matches!(tokens.word(*index), Some("ref" | "mut")))
                .filter(|index| index + 1 == field.end);
            if name.and_then(|index| tokens.word(index)) == Some("answer") {
                let at = tokens.bytes(start).start;
                self.edits.push((at..at, "result: ".to_owned()));
            }
        }
    }

    /// `PreviewConditionResult::from_answer(&x)` and `from(&x)` copied an answer into a result. They
    /// are one type now, so each becomes `x.clone()`.
    fn clone_instead(&mut self, index: usize) {
        let tokens = self.tokens;
        let mut start = index;
        while let Some(qualifier) = tokens.qualifier(start) {
            start = qualifier;
        }
        let start = tokens.bytes(start).start;
        let call = tokens
            .close(index + 1, Delimiter::Parenthesis)
            .map(|close| (close, tokens.parts(index + 1, close)));
        let Some((close, arguments)) = call else {
            let path = start..tokens.bytes(index).end;
            self.edits.push((path, "Clone::clone".to_owned()));
            return;
        };
        let [argument] = arguments.as_slice() else {
            return;
        };
        let value = argument.start + usize::from(tokens.is_mark(argument.start, '&'));
        let value = value..argument.end;
        if value.is_empty() {
            return;
        }
        let (before, after) = if self.is_postfix(value.clone()) {
            ("", ".clone()")
        } else {
            ("(", ").clone()")
        };
        let head = start..tokens.bytes(value.start).start;
        let tail = tokens.bytes(value.end - 1).end..tokens.bytes(close).end;
        self.edits.push((head, before.to_owned()));
        self.edits.push((tail, after.to_owned()));
    }

    /// Whether a method call after these tokens applies to all of them.
    fn is_postfix(&self, mut value: Range<usize>) -> bool {
        let tokens = self.tokens;
        while value.start < value.end {
            let index = value.start;
            let part_of_path = tokens.word(index).is_some_and(|word| word != "as")
                || tokens.is_literal(index)
                || ['.', ':', '?']
                    .iter()
                    .any(|mark| tokens.is_mark(index, *mark))
                || tokens.close(index, Delimiter::Parenthesis).is_some()
                || tokens.close(index, Delimiter::Bracket).is_some();
            if !part_of_path {
                return false;
            }
            value.start = tokens.after(index);
        }
        true
    }
}
