//! A file's lines, apart from their comments.
use crate::script::syntax::SourceLine;

#[derive(Clone)]
pub(super) struct Line<'a> {
    pub(super) at: SourceLine<'a>,
    pub(super) text: &'a str,
    pub(super) comments: Vec<&'a str>,
    /// Whether there's more text after a comment.
    pub(super) is_split: bool,
}

impl<'a> Line<'a> {
    /// The rest of a line whose start is read.
    pub(super) const fn rest(at: SourceLine<'a>, text: &'a str) -> Self {
        Self {
            at,
            text,
            comments: Vec::new(),
            is_split: false,
        }
    }
}

pub(super) fn lines(source: &str) -> Vec<Line<'_>> {
    let mut in_comment = false;
    source
        .lines()
        .enumerate()
        .map(|(index, text)| {
            let at = SourceLine {
                line_number: index + 1,
                text,
            };
            read(at, &mut in_comment)
        })
        .collect()
}

fn read<'a>(at: SourceLine<'a>, in_comment: &mut bool) -> Line<'a> {
    let mut line = Line::rest(at, "");
    let mut rest = at.text;
    loop {
        if *in_comment {
            let Some((comment, after)) = rest.split_once("*/") else {
                line.comments.push(rest.trim());
                break;
            };
            line.comments.push(comment.trim());
            *in_comment = false;
            rest = after;
        }
        let start = comment_start(rest);
        let (text, comment) = rest.split_at(start);
        if !text.trim().is_empty() {
            if line.text.is_empty() {
                line.text = text.trim();
            } else {
                line.is_split = true;
            }
        }
        if let Some(comment) = comment.strip_prefix("//") {
            line.comments.push(comment.trim());
            break;
        }
        let Some(comment) = comment.strip_prefix("/*") else {
            break;
        };
        *in_comment = true;
        rest = comment;
    }
    line.comments.retain(|comment| !comment.is_empty());
    line
}

fn comment_start(text: &str) -> usize {
    let mut is_escaped = false;
    for (index, character) in text.char_indices() {
        let rest = &text[index..];
        if is_escaped {
            is_escaped = false;
        } else if character == '\\' {
            is_escaped = true;
        } else if rest.starts_with("//") || rest.starts_with("/*") {
            return index;
        }
    }
    text.len()
}
