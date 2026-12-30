//! Conditionals that go over several lines.
use super::content::is_sequence;
use super::lines::Line;
use super::scan::{Braces, braces, condition};
use super::syntax::{Asks, Branch, ItemKind};
use super::weave::Reader;
use crate::script::syntax::{MAX_NESTING, Problem, SourceLine};
use crate::{MigrationRemedy, guidance::Advice};

/// The lines after a `-` in a conditional, up to the next.
struct Part<'a> {
    at: SourceLine<'a>,
    /// What's before the colon.
    asks: Option<&'a str>,
    lines: Vec<Line<'a>>,
}

impl<'a> Reader<'_, 'a> {
    /// The lines up to the end of braces that are open, after `first`. What follows them on their
    /// last line is an error in Ink unless it's text.
    pub(super) fn enclosed(&mut self, first: &'a str) -> (Vec<Line<'a>>, &'a str) {
        let start = self.last;
        let mut lines = Vec::new();
        let Braces::Depth(mut depth) = braces(first, 1) else {
            return (lines, "");
        };
        while let Some(line) = self.next() {
            match braces(line.text, depth) {
                Braces::Depth(open) => {
                    depth = open;
                    lines.push(line);
                }
                Braces::End(end) => {
                    let (text, after) = (line.text[..end].trim_end(), line.text[end + 1..].trim());
                    if !(text.is_empty() && line.comments.is_empty()) {
                        lines.push(Line { text, ..line });
                    }
                    return (lines, after);
                }
            }
        }
        if let Some(at) = start {
            let problem = Problem::new(at, "This `{` has no `}`.");
            self.problems.push(problem);
        }
        (lines, "")
    }

    /// Reads the rest of a block whose first line has `first` after its `{`.
    pub(super) fn block(&mut self, at: SourceLine<'a>, first: &'a str) -> ItemKind<'a> {
        let (lines, after) = self.enclosed(first);
        let unsupported = |detail: Advice| ItemKind::Unsupported {
            detail,
            ends: false,
        };
        if !after.is_empty() {
            return unsupported("Put what follows this `}` on a line of its own.".into());
        }
        let first = first.trim();
        let (asks, text) = match condition(first) {
            Some((asks, text)) => (Some(asks), text.trim()),
            None => (None, first),
        };
        if is_sequence(asks.unwrap_or(text)) {
            return unsupported(Advice::with(SEQUENCE, MigrationRemedy::Sequence));
        }
        if self.open_levels == MAX_NESTING {
            self.give_up(at);
            return unsupported(UNREADABLE.into());
        }
        let mut lines = lines;
        if !text.is_empty() {
            lines.insert(0, Line::rest(at, text));
        }
        let (opening, parts) = parts(lines);
        let is_silent = opening.iter().all(|line| line.text.is_empty());
        let is_switch = asks.is_some()
            && is_silent
            && parts.first().is_some_and(|part| part.asks != Some("else"));
        let mut branches = Vec::with_capacity(parts.len() + 1);
        match asks {
            Some(asks) if !is_switch => {
                branches.push(self.branch(at, Asks::Condition(asks), opening));
            }
            None if !is_silent => return unsupported(UNREADABLE.into()),
            _ => {}
        }
        for part in parts {
            let asks = match (part.asks, asks) {
                (None, _) => return unsupported(UNREADABLE.into()),
                (Some("else"), _) => Asks::Nothing,
                (Some(value), Some(subject)) if is_switch => Asks::Case { subject, value },
                (Some(condition), _) => Asks::Condition(condition),
            };
            branches.push(self.branch(part.at, asks, part.lines));
        }
        ItemKind::Branches(branches)
    }

    fn branch(&mut self, at: SourceLine<'a>, asks: Asks<'a>, lines: Vec<Line<'a>>) -> Branch<'a> {
        let mut reader = Reader {
            lines: lines.into(),
            choices: &mut *self.choices,
            last: None,
            open_levels: self.open_levels + 1,
            problems: Vec::new(),
        };
        let items = reader.items();
        self.problems.append(&mut reader.problems);
        Branch { at, asks, items }
    }
}

/// The lines before the first `-` that's a branch, and each branch.
fn parts(lines: Vec<Line<'_>>) -> (Vec<Line<'_>>, Vec<Part<'_>>) {
    let mut opening = Vec::new();
    let mut parts: Vec<Part<'_>> = Vec::new();
    let mut depth = 0;
    for line in lines {
        let is_outside = depth == 0;
        // The lines are what one pair of braces is around, so another is always open.
        if let Braces::Depth(open) = braces(line.text, depth + 1) {
            depth = open - 1;
        }
        let starts_part = is_outside && line.text.starts_with('-') && !line.text.starts_with("->");
        if starts_part {
            let text = line.text[1..].trim_start();
            let (asks, text) = match condition(text) {
                Some((asks, text)) => (Some(asks), text.trim()),
                None => (None, text),
            };
            parts.push(Part {
                at: line.at,
                asks,
                lines: vec![Line { text, ..line }],
            });
        } else {
            let last = parts.last_mut().map(|part| &mut part.lines);
            last.unwrap_or(&mut opening).push(line);
        }
    }
    (opening, parts)
}

pub(super) const SEQUENCE: &str =
    "Recite has no sequences, cycles or shuffles. Use a condition to choose between texts.";
const UNREADABLE: &str =
    "Recite can't convert these braces. Put a condition or `else` before each branch.";
