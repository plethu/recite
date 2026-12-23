//! What a file's `use` declarations bring into scope, and how to take one of them out.

use std::ops::Range;

use proc_macro2::Delimiter;

use super::tokens::Tokens;

pub(super) struct Import {
    /// The full path; `*` for a glob, and the module itself for `self`.
    path: Vec<String>,
    /// Where its name is among the tokens.
    pub(super) name_index: usize,
    /// Whether `as` gives it another name.
    pub(super) renamed: bool,
    /// The brace of the module or block it is in.
    pub(super) scope_index: Option<usize>,
    /// The text to delete to remove it.
    pub(super) removal: Range<usize>,
}

impl Import {
    /// Whether it brings in `name` from `recite_runtime::preview`, directly or with the module.
    pub(super) fn brings(&self, name: &str) -> bool {
        self.in_preview().is_some_and(|rest| {
            rest.first()
                .is_none_or(|first| first == name || first == "*")
        })
    }

    /// The path below `recite_runtime::preview`.
    pub(super) fn in_preview(&self) -> Option<&[String]> {
        match self.path.as_slice() {
            [krate, module, rest @ ..] if krate == "recite_runtime" && module == "preview" => {
                Some(rest)
            }
            _ => None,
        }
    }
}

pub(super) fn imports(text: &str, tokens: &Tokens) -> Vec<Import> {
    let mut reader = Reader {
        text,
        tokens,
        imports: Vec::new(),
    };
    let mut braces = Vec::new();
    for index in 0..tokens.len() {
        if tokens.close(index, Delimiter::Brace).is_some() {
            braces.push(index);
        } else if tokens
            .open_of(index)
            .is_some_and(|open| braces.last() == Some(&open))
        {
            braces.pop();
        } else if tokens.word(index) == Some("use") {
            let removal = reader.statement(index);
            reader.tree(index + 1, Vec::new(), braces.last().copied(), removal);
        }
    }
    reader.imports
}

struct Reader<'a> {
    text: &'a str,
    tokens: &'a Tokens,
    imports: Vec<Import>,
}

impl Reader<'_> {
    fn tree(
        &mut self,
        mut index: usize,
        mut path: Vec<String>,
        scope_index: Option<usize>,
        removal: Range<usize>,
    ) {
        let tokens = self.tokens;
        if tokens.is_path_separator(index) {
            index += 2;
        }
        while let Some(word) = tokens.word(index) {
            if word != "self" || path.is_empty() {
                path.push(word.to_owned());
            }
            if !tokens.is_path_separator(index + 1) {
                self.imports.push(Import {
                    path,
                    name_index: index,
                    renamed: tokens.word(index + 1) == Some("as"),
                    scope_index,
                    removal,
                });
                return;
            }
            index += 3;
        }
        if tokens.is_mark(index, '*') {
            path.push("*".to_owned());
            self.imports.push(Import {
                path,
                name_index: index,
                renamed: false,
                scope_index,
                removal,
            });
        } else if let Some(close) = tokens.close(index, Delimiter::Brace) {
            let parts = tokens.parts(index, close);
            for (position, part) in parts.iter().enumerate() {
                let removal = match (position, parts.get(position + 1)) {
                    (0, None) => removal.clone(),
                    (_, Some(next)) => {
                        tokens.bytes(part.start).start..tokens.bytes(next.start).start
                    }
                    (_, None) => {
                        tokens.bytes(parts[position - 1].end - 1).end
                            ..tokens.bytes(part.end - 1).end
                    }
                };
                self.tree(part.start, path.clone(), scope_index, removal);
            }
        }
    }

    /// The whole declaration, with its attributes, visibility and line.
    fn statement(&self, keyword_index: usize) -> Range<usize> {
        let tokens = self.tokens;
        let mut start = keyword_index;
        let before = |index: usize| index.checked_sub(1);
        let restricted = before(start).and_then(|close| tokens.open_of(close));
        if let Some(public) = before(restricted.unwrap_or(start))
            && tokens.word(public) == Some("pub")
        {
            start = public;
        }
        while let Some(open) = before(start).and_then(|close| tokens.open_of(close))
            && tokens.close(open, Delimiter::Bracket).is_some()
            && let Some(hash) = before(open)
            && tokens.is_mark(hash, '#')
        {
            start = hash;
        }
        let mut end = keyword_index;
        while end + 1 < tokens.len() && !tokens.is_mark(end, ';') {
            end = tokens.after(end);
        }
        let mut bytes = tokens.bytes(start).start..tokens.bytes(end.min(tokens.len() - 1)).end;
        let line = self.text[..bytes.start].trim_end_matches([' ', '\t']);
        if line.is_empty() || line.ends_with('\n') {
            bytes.start = line.len();
            let rest = &self.text[bytes.end..];
            let newline = rest.len() - rest.trim_prefix('\r').trim_prefix('\n').len();
            bytes.end += newline;
        }
        bytes
    }
}
