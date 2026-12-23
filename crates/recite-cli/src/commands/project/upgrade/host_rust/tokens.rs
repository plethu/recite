//! A Rust file as one flat run of tokens, macro bodies included.

use std::ops::Range;

use proc_macro2::{Delimiter, TokenStream, TokenTree};

enum Kind {
    Word(String),
    Mark(char),
    Literal,
    Open {
        delimiter: Delimiter,
        close_index: usize,
    },
    Close {
        open_index: usize,
    },
}

struct Token {
    kind: Kind,
    bytes: Range<usize>,
}

pub(super) struct Tokens(Vec<Token>);

impl Tokens {
    /// None when the text isn't Rust.
    pub(super) fn read(text: &str) -> Option<Self> {
        let source = text.trim_prefix('\u{feff}');
        let mut tokens = Self(Vec::new());
        tokens.push_all(source.parse().ok()?, text.len() - source.len());
        Some(tokens)
    }

    fn push_all(&mut self, stream: TokenStream, offset: usize) {
        let bytes = |span: proc_macro2::Span| {
            let range = span.byte_range();
            range.start + offset..range.end + offset
        };
        for tree in stream {
            let (kind, span) = match tree {
                TokenTree::Ident(word) => (Kind::Word(word.to_string()), word.span()),
                TokenTree::Punct(mark) => (Kind::Mark(mark.as_char()), mark.span()),
                TokenTree::Literal(literal) => (Kind::Literal, literal.span()),
                TokenTree::Group(group) => {
                    let open_index = self.0.len();
                    let delimiter = group.delimiter();
                    self.0.push(Token {
                        kind: Kind::Literal,
                        bytes: bytes(group.span_open()),
                    });
                    self.push_all(group.stream(), offset);
                    let close_index = self.0.len();
                    self.0[open_index].kind = Kind::Open {
                        delimiter,
                        close_index,
                    };
                    (Kind::Close { open_index }, group.span_close())
                }
            };
            self.0.push(Token {
                kind,
                bytes: bytes(span),
            });
        }
    }

    pub(super) fn words(&self) -> impl Iterator<Item = (usize, &str)> {
        (0..self.0.len()).filter_map(|index| Some((index, self.word(index)?)))
    }

    pub(super) fn word(&self, index: usize) -> Option<&str> {
        match &self.0.get(index)?.kind {
            Kind::Word(word) => Some(word),
            _ => None,
        }
    }

    pub(super) fn is_mark(&self, index: usize, mark: char) -> bool {
        matches!(self.0.get(index), Some(Token { kind: Kind::Mark(found), .. }) if *found == mark)
    }

    pub(super) fn is_literal(&self, index: usize) -> bool {
        matches!(
            self.0.get(index),
            Some(Token {
                kind: Kind::Literal,
                ..
            })
        )
    }

    pub(super) fn is_path_separator(&self, index: usize) -> bool {
        self.is_mark(index, ':') && self.is_mark(index + 1, ':')
    }

    /// The token that closes the group opened at `index`.
    pub(super) fn close(&self, index: usize, delimiter: Delimiter) -> Option<usize> {
        match self.0.get(index)?.kind {
            Kind::Open {
                delimiter: found,
                close_index,
            } if found == delimiter => Some(close_index),
            _ => None,
        }
    }

    pub(super) fn open_of(&self, index: usize) -> Option<usize> {
        match self.0.get(index)?.kind {
            Kind::Close { open_index } => Some(open_index),
            _ => None,
        }
    }

    /// The word before the `::` that leads to `index`.
    pub(super) fn qualifier(&self, index: usize) -> Option<usize> {
        let separator = index.checked_sub(2)?;
        let word = separator.checked_sub(1)?;
        (self.is_path_separator(separator) && self.word(word).is_some()).then_some(word)
    }

    /// The comma-separated parts of the group opened at `open_index`. Commas between a closure's
    /// parameters or in a generic argument list separate parts too.
    pub(super) fn parts(&self, open_index: usize, close_index: usize) -> Vec<Range<usize>> {
        let mut parts = Vec::new();
        let mut start = open_index + 1;
        let mut index = start;
        while index < close_index {
            if self.is_mark(index, ',') {
                parts.push(start..index);
                start = index + 1;
            }
            index = self.after(index);
        }
        parts.push(start..close_index);
        parts.retain(|part| !part.is_empty());
        parts
    }

    /// The token after `index`, or after the group it opens.
    pub(super) fn after(&self, index: usize) -> usize {
        match self.0[index].kind {
            Kind::Open { close_index, .. } => close_index + 1,
            _ => index + 1,
        }
    }

    /// Where `index` lands once any attributes that start there are passed.
    pub(super) fn after_attributes(&self, mut index: usize) -> usize {
        while self.is_mark(index, '#')
            && let Some(close) = self.close(index + 1, Delimiter::Bracket)
        {
            index = close + 1;
        }
        index
    }

    pub(super) fn bytes(&self, index: usize) -> Range<usize> {
        self.0[index].bytes.clone()
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
}
