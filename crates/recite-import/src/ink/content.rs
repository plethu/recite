//! One line's text, tags, bullets and divert.
use super::scan::{alternatives, braced, condition, find, name};
use super::syntax::{Content, Divert};
use crate::MigrationRemedy;

/// What a line starts with that gives it a place in the weave.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Bullet {
    Choice { is_sticky: bool },
    Gather,
}

/// The bullets a line starts with, how many there are, and what follows them.
pub(super) fn bullets(text: &str) -> Option<(Bullet, usize, &str)> {
    let bullet = match text.chars().next()? {
        '*' => Bullet::Choice { is_sticky: false },
        '+' => Bullet::Choice { is_sticky: true },
        '-' if !text.starts_with("->") => Bullet::Gather,
        _ => return None,
    };
    let is_bullet = |rest: &str| match bullet {
        Bullet::Choice { .. } => rest.starts_with(['*', '+']),
        Bullet::Gather => rest.starts_with('-') && !rest.starts_with("->"),
    };
    let mut count = 0;
    let mut rest = text;
    while is_bullet(rest) {
        count += 1;
        rest = rest[1..].trim_start();
    }
    Some((bullet, count, rest))
}

/// The label in brackets at the start of `text`, and what follows it.
pub(super) fn label(text: &str) -> (Option<&str>, &str) {
    let read = || {
        let (label, rest) = name(text.strip_prefix('(')?.trim_start())?;
        Some((label, rest.trim_start().strip_prefix(')')?.trim_start()))
    };
    read().map_or((None, text), |(label, rest)| (Some(label), rest))
}

/// A line's text with the tags and divert after it.
pub(super) fn content(text: &str) -> Content<'_> {
    let (before, after) = text.split_at(find(text, |rest| rest.starts_with("->")));
    let (text, tags) = before.split_at(find(before, |rest| rest.starts_with('#')));
    let (divert, late_tags) = after.split_at(find(after, |rest| rest.starts_with('#')));
    Content {
        // The spaces around a choice's `[` are part of what it says.
        text: if text.trim().is_empty() { "" } else { text },
        tags: if tags.is_empty() { late_tags } else { tags }.trim(),
        divert: self::divert(divert),
    }
}

fn divert(text: &str) -> Option<Divert<'_>> {
    let ends = |detail, remedy| {
        Some(Divert::Unsupported {
            detail,
            ends: true,
            remedy,
        })
    };
    let rest = text.trim_prefix("->").trim();
    if rest.starts_with("->") {
        return ends(
            "Recite has no tunnels. Replace `->->` with a jump to where the story continues.",
            Some(MigrationRemedy::Tunnel),
        );
    }
    if let Some((_, after)) = rest.split_once("->") {
        return Some(Divert::Unsupported {
            detail: "Recite has no tunnels. Put what comes next in a new knot, and jump to it \
                     at the end of the tunnel.",
            ends: !after.trim().is_empty(),
            remedy: Some(MigrationRemedy::Tunnel),
        });
    }
    let is_path = |target: &str| {
        let mut parts = target.split('.');
        parts.all(|part| name(part).is_some_and(|(_, rest)| rest.is_empty()))
    };
    match rest {
        // A choice with only an arrow plays the lines after it.
        "" => None,
        "END" | "DONE" => Some(Divert::End),
        target if is_path(target) => Some(Divert::To(target)),
        _ => ends(
            "Recite's blocks have no parameters. Set a `VAR` before the jump instead.",
            rest.contains('(')
                .then_some(MigrationRemedy::KnotWithParameters),
        ),
    }
}

/// What a pair of braces does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Braced<'a> {
    /// Shows what an expression is worth.
    Value(&'a str),
    /// One text or another.
    Either {
        condition: &'a str,
        met: &'a str,
        otherwise: Option<&'a str>,
    },
    /// Texts that take turns.
    Sequence,
    Unreadable,
}

/// Names for the ways that texts take turns.
const SEQUENCES: [&str; 4] = ["cycle", "once", "shuffle", "stopping"];

pub(super) fn is_sequence(text: &str) -> bool {
    text.starts_with(['&', '~', '$', '!'])
        || text
            .split_whitespace()
            .next()
            .is_some_and(|word| SEQUENCES.contains(&word))
}

/// What the braces around `inner` do.
pub(super) fn read_braces(inner: &str) -> Braced<'_> {
    let inner = inner.trim_start();
    if let Some((condition, rest)) = condition(inner) {
        if is_sequence(condition) {
            return Braced::Sequence;
        }
        return match alternatives(rest)[..] {
            [met] => Braced::Either {
                condition,
                met,
                otherwise: None,
            },
            [met, otherwise] => Braced::Either {
                condition,
                met,
                otherwise: Some(otherwise),
            },
            _ => Braced::Unreadable,
        };
    }
    if is_sequence(inner) || alternatives(inner).len() > 1 && !inner.contains("||") {
        return Braced::Sequence;
    }
    Braced::Value(inner.trim())
}

/// The conditions at the start of a choice, and what follows them.
pub(super) fn conditions(text: &str) -> (Vec<&str>, &str) {
    let mut conditions = Vec::new();
    let mut rest = text;
    while let Some((inner, after)) = braced(rest)
        // In front of a choice, a `!` is a `not`.
        && let Braced::Value(_) = read_braces(inner.trim_start().trim_start_matches('!'))
    {
        conditions.push(inner.trim());
        rest = after.trim_start();
    }
    (conditions, rest)
}

/// Whether a divert or tag is somewhere in the braces of `text`.
pub(super) fn has_jump_or_tag_inside(text: &str) -> bool {
    let mut rest = text;
    loop {
        rest = &rest[find(rest, |rest| rest.starts_with('{'))..];
        let Some((inner, after)) = braced(rest) else {
            return false;
        };
        if let Braced::Either { met, otherwise, .. } = read_braces(inner) {
            let is_wanted = |text: &str| {
                find(text, |rest| rest.starts_with("->") || rest.starts_with('#')) < text.len()
                    || has_jump_or_tag_inside(text)
            };
            if is_wanted(met) || otherwise.is_some_and(is_wanted) {
                return true;
            }
        }
        rest = after;
    }
}
