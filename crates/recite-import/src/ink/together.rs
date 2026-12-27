//! Which choices Ink offers at the same time.
use super::syntax::{Branch as InkBranch, Item, ItemKind};

/// What comes after some items.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum After {
    /// Nothing, so the story stops there.
    End,
    /// A wait for the player, if there's a choice to wait for. Otherwise the story carries on.
    Wait,
    More,
}

/// Whether `item` has choices that Ink offers along with any after it.
pub(super) fn offers_choices(item: &Item<'_>) -> bool {
    match &item.kind {
        ItemKind::Choices(_) => true,
        ItemKind::Branches(branches) => branches
            .iter()
            .any(|branch| branch.items.iter().any(offers_choices)),
        _ => false,
    }
}

/// What happens after choices that `items` follow, if Ink waits for one of them first.
pub(super) fn waits(items: &[Item<'_>], after: After) -> Option<After> {
    let mut following = items
        .iter()
        .filter(|item| !matches!(item.kind, ItemKind::Comment(_)));
    match following.next() {
        Some(item) => matches!(item.kind, ItemKind::Wait).then_some(After::Wait),
        None => (after != After::More).then_some(after),
    }
}

/// How many of `items` lead up to one group of choices, if what's in them can all be put before it.
pub(super) fn offered_together(items: &[Item<'_>], after: After) -> Option<usize> {
    for (index, item) in items.iter().enumerate() {
        match &item.kind {
            // A gather follows.
            ItemKind::Choices(_) => return Some(index + 1),
            ItemKind::Wait => return Some(index),
            ItemKind::Branches(branches) if branches.iter().all(offers_last) => {}
            _ if only_speaks(item) => {}
            _ => return None,
        }
    }
    (after != After::More).then_some(items.len())
}

/// Whether `branch` has nothing but text, and choices after it.
fn offers_last(branch: &InkBranch<'_>) -> bool {
    let before = match branch.items.split_last() {
        Some((last, before)) if matches!(last.kind, ItemKind::Choices(_)) => before,
        _ => &branch.items,
    };
    before.iter().all(only_speaks)
}

/// Whether `item` changes nothing that a condition can ask about, and goes nowhere.
fn only_speaks(item: &Item<'_>) -> bool {
    match &item.kind {
        ItemKind::Comment(_) | ItemKind::Tags(_) => true,
        ItemKind::Text(content) => content.divert.is_none(),
        ItemKind::Branches(branches) => branches
            .iter()
            .all(|branch| branch.items.iter().all(only_speaks)),
        _ => false,
    }
}
