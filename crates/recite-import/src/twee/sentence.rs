//! Which of the links on a line are part of what it says.
//!
//! `You can [[go home|Home]].` still says "go home" once the link is a choice, but a link that
//! stands alone doesn't have to.
use super::syntax::{Asks, Branch, Item, ItemKind};
use super::words::{Part, Piece};
use crate::guidance::Advice;
use crate::script::wording::TOO_MANY;

/// The most branches that one line's text can choose from.
const MOST_BRANCHES: usize = 16;

/// What's on one side of a link on its line.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Beside {
    /// Nothing, a separator, another link, or a sentence of its own.
    Nothing,
    Sentence,
}

impl Beside {
    /// What `item` is to a link after it, or before it if `is_after`. Nothing if it can't be seen.
    fn of(item: &Item<'_>, is_after: bool) -> Option<Self> {
        let is_apart = match &item.kind {
            ItemKind::Text(text) if text.trim().is_empty() => return None,
            ItemKind::Text(text) => {
                text.chars().all(is_separator) || !is_after && ends_sentence(text)
            }
            ItemKind::Show(_) => false,
            ItemKind::LineBreak | ItemKind::Link(_) => true,
            _ => return None,
        };
        Some(if is_apart {
            Self::Nothing
        } else {
            Self::Sentence
        })
    }
}

fn is_separator(character: char) -> bool {
    character.is_whitespace() || "|•·-–—/,.*:;>~→".contains(character)
}

fn ends_sentence(text: &str) -> bool {
    let closing = |character: char| character.is_whitespace() || "\"”’)'".contains(character);
    let text = text.trim_end_matches(closing);
    text.ends_with(['.', '!', '?', '…', ':', '。', '！', '？', '：'])
}

/// Whether a link after `items` would stand alone.
pub(super) fn ends_apart(items: &[Item<'_>]) -> bool {
    let line = items.iter().rev();
    let line = line.take_while(|item| !matches!(item.kind, ItemKind::Break));
    let mut beside = line.filter_map(|item| Beside::of(item, false));
    beside.next() != Some(Beside::Sentence)
}

/// What the items on one line say, without the links that stand alone.
pub(super) fn pieces<'a>(items: &[Item<'a>]) -> Result<Vec<Piece<'a>>, Advice> {
    let mut line = Line::default();
    let pieces = line.read(items, Beside::Nothing, Beside::Nothing)?;
    // Only separators are left.
    let is_silent = line.has_buttons && !line.says;
    Ok(if is_silent { Vec::new() } else { pieces })
}

#[derive(Default)]
struct Line {
    /// Whether any link stands alone.
    has_buttons: bool,
    says: bool,
}

impl Line {
    /// `before` and `after` are what's beside all of `items`.
    fn read<'a>(
        &mut self,
        items: &[Item<'a>],
        before: Beside,
        after: Beside,
    ) -> Result<Vec<Piece<'a>>, Advice> {
        let mut pieces = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let mut earlier = items[..index].iter().rev();
            let mut later = items[index + 1..].iter();
            let before = earlier
                .find_map(|item| Beside::of(item, false))
                .unwrap_or(before);
            let after = later
                .find_map(|item| Beside::of(item, true))
                .unwrap_or(after);
            let part = match &item.kind {
                ItemKind::Text(text) => {
                    self.says |= !text.chars().all(is_separator);
                    Part::Text(text.clone())
                }
                ItemKind::Show(source) => {
                    self.says = true;
                    Part::Show(source)
                }
                ItemKind::LineBreak => Part::LineBreak,
                ItemKind::Style { name, opens } => Part::Style {
                    name,
                    opens: *opens,
                },
                ItemKind::Link(_) if before == Beside::Nothing && after == Beside::Nothing => {
                    self.has_buttons = true;
                    continue;
                }
                ItemKind::Link(link) => {
                    self.says = true;
                    pieces.append(&mut self.read(&link.label, before, after)?);
                    continue;
                }
                ItemKind::If(branches) if branches.len() > MOST_BRANCHES => {
                    return Err(TOO_MANY.into());
                }
                ItemKind::If(branches) => {
                    pieces.append(&mut self.either(branches, before, after)?);
                    continue;
                }
                _ => continue,
            };
            pieces.push(Piece::Said(part));
        }
        Ok(pieces)
    }

    fn either<'a>(
        &mut self,
        branches: &[Branch<'a>],
        before: Beside,
        after: Beside,
    ) -> Result<Vec<Piece<'a>>, Advice> {
        let Some((first, rest)) = branches.split_first() else {
            return Ok(Vec::new());
        };
        let met = self.read(&first.items, before, after)?;
        if first.asks == Asks::Nothing {
            return Ok(met);
        }
        Ok(vec![Piece::Either {
            condition: first.asks,
            met,
            otherwise: self.either(rest, before, after)?,
        }])
    }
}
