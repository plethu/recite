//! Reads back what an export leaves in comments because Twee has no place for it.
use super::expression::{exported, exported_effect};
use super::syntax::{Asks, Branch, Item, ItemKind};
use crate::script::syntax::SourceLine;

/// What an export calls a link that stands for a jump.
const JUMP: &str = "→";

/// An `if` whose end hasn't been read.
struct Open<'a> {
    at: SourceLine<'a>,
    branches: Vec<Branch<'a>>,
    /// What's before it.
    before: Vec<Item<'a>>,
}

/// `items` with conditions, effects and jumps where the comments say, or as they are if any `if`
/// has no end.
pub(super) fn restored(items: Vec<Item<'_>>) -> Vec<Item<'_>> {
    if !is_balanced(&items) {
        return items;
    }
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut here = Vec::new();
    let mut needs = None;
    for mut item in items {
        let at = item.at;
        match note(&item) {
            Some(Note::If(source)) => {
                let branch = Branch {
                    at,
                    asks: Asks::Exported(source),
                    items: Vec::new(),
                };
                open.push(Open {
                    at,
                    branches: vec![branch],
                    before: std::mem::take(&mut here),
                });
            }
            Some(Note::Else(asks)) => {
                if let Some(Open { branches, .. }) = open.last_mut() {
                    end_branch(branches, &mut here);
                    branches.push(Branch {
                        at,
                        asks,
                        items: Vec::new(),
                    });
                }
            }
            Some(Note::EndIf) => {
                if let Some(mut ended) = open.pop() {
                    end_branch(&mut ended.branches, &mut here);
                    here = ended.before;
                    here.push(Item {
                        at: ended.at,
                        last: item.last,
                        kind: ItemKind::If(ended.branches),
                    });
                }
            }
            Some(Note::Needs(source)) => needs = Some(Asks::Exported(source)),
            Some(Note::Other(kind)) => here.push(Item { kind, ..item }),
            None => {
                if let ItemKind::Link(link) = &mut item.kind {
                    link.needs = needs.take();
                }
                here.push(item);
            }
        }
    }
    here
}

fn end_branch<'a>(branches: &mut [Branch<'a>], items: &mut Vec<Item<'a>>) {
    if let Some(branch) = branches.last_mut() {
        branch.items = std::mem::take(items);
    }
}

fn is_balanced(items: &[Item<'_>]) -> bool {
    let mut depth = 0_usize;
    for item in items {
        match note(item) {
            Some(Note::If(_)) => depth += 1,
            Some(Note::Else(_)) if depth == 0 => return false,
            Some(Note::EndIf) => match depth.checked_sub(1) {
                Some(outer) => depth = outer,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0
}

/// What an export means by an item.
enum Note<'a> {
    If(&'a str),
    Else(Asks<'a>),
    EndIf,
    Needs(&'a str),
    Other(ItemKind<'a>),
}

fn note<'a>(item: &Item<'a>) -> Option<Note<'a>> {
    let comment = match &item.kind {
        ItemKind::Comment(comment) => *comment,
        ItemKind::Link(link) => {
            let is_jump = matches!(link.label.as_slice(), [Item { kind: ItemKind::Text(text), .. }] if text == JUMP);
            return is_jump.then(|| Note::Other(ItemKind::GoTo(link.target.clone())));
        }
        _ => return None,
    };
    let asked = |keyword| {
        let source = comment.strip_prefix(keyword)?;
        exported(source).is_ok().then_some(source)
    };
    Some(match comment {
        "else" => Note::Else(Asks::Nothing),
        "end if" => Note::EndIf,
        "end" => Note::Other(ItemKind::Stop),
        _ => {
            if let Some(source) = asked("if ") {
                Note::If(source)
            } else if let Some(source) = asked("else if ") {
                Note::Else(Asks::Exported(source))
            } else if let Some(source) = asked("needs ") {
                Note::Needs(source)
            } else {
                Note::Other(ItemKind::Effect(exported_effect(comment)?))
            }
        }
    })
}
