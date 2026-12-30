//! The lines of a knot or stitch as items, with each choice's lines inside it.
use crate::{MigrationRemedy, guidance::Advice};
use std::collections::VecDeque;

use super::content::{
    Braced, Bullet, bullets, conditions, content, has_jump_or_tag_inside, label, read_braces,
};
use super::lines::Line;
use super::scan::{self, after_word, braced, find, unclosed};
use super::syntax::{Asks, Branch, Choice, Content, Flow, Item, ItemKind};
use crate::script::syntax::{MAX_NESTING, Problem, SourceLine};

/// How Ink waits for the player after choices in a conditional.
const WAIT: &str = "CHOICE_COUNT() > 0";

pub(super) struct Reader<'c, 'a> {
    pub(super) lines: VecDeque<Line<'a>>,
    /// How many choices the story has so far.
    pub(super) choices: &'c mut usize,
    /// The last line taken from `lines`.
    pub(super) last: Option<SourceLine<'a>>,
    pub(super) open_levels: usize,
    pub(super) problems: Vec<Problem<'a>>,
}

/// Reads the lines of a knot or stitch.
pub(super) fn flow<'a>(lines: Vec<Line<'a>>, choices: &mut usize) -> Flow<'a> {
    let written = lines.iter().map(|line| line.at).collect();
    let mut reader = Reader {
        lines: lines.into(),
        choices,
        last: None,
        open_levels: 0,
        problems: Vec::new(),
    };
    let deep = reader
        .lines
        .iter()
        .find(|line| scan::depth(line.text) > MAX_NESTING);
    if let Some(at) = deep.map(|line| line.at) {
        reader.give_up(at);
    }
    let items = reader.items();
    Flow {
        lines: written,
        items,
        problems: reader.problems,
    }
}

impl<'a> Reader<'_, 'a> {
    pub(super) fn items(&mut self) -> Vec<Item<'a>> {
        let mut items = Vec::new();
        self.level(1, &mut items);
        items
    }

    pub(super) fn next(&mut self) -> Option<Line<'a>> {
        let line = self.lines.pop_front()?;
        if !line.at.text.trim().is_empty() {
            self.last = Some(line.at);
        }
        Some(line)
    }

    /// Reads up to a line that belongs to an outer level.
    fn level(&mut self, depth: usize, items: &mut Vec<Item<'a>>) {
        while let Some(line) = self.lines.front() {
            let at = line.at;
            let Some((bullet, count, rest)) = bullets(line.text) else {
                if let Some(line) = self.next() {
                    self.line(line, items);
                }
                continue;
            };
            if count < depth {
                return;
            }
            if self.open_levels == MAX_NESTING {
                self.give_up(at);
                return;
            }
            if count > depth {
                self.open_levels += 1;
                self.level(count, items);
                self.open_levels -= 1;
                continue;
            }
            match bullet {
                Bullet::Choice { .. } => {
                    let choices = self.choices(depth);
                    items.push(Item {
                        at,
                        last: self.last.unwrap_or(at),
                        kind: ItemKind::Choices(choices),
                    });
                }
                Bullet::Gather => {
                    let Some(line) = self.next() else {
                        return;
                    };
                    let (label, rest) = label(rest);
                    items.extend(label.map(|label| Item::on(at, ItemKind::Label(label))));
                    self.lines.push_front(Line { text: rest, ..line });
                }
            }
        }
    }

    pub(super) fn give_up(&mut self, at: SourceLine<'a>) {
        self.lines.clear();
        let detail = format!(
            "This is nested more than {MAX_NESTING} levels deep. Move some of it to another knot."
        );
        self.problems.push(Problem::new(at, detail));
    }

    /// Reads the choices that are offered together.
    fn choices(&mut self, depth: usize) -> Vec<Choice<'a>> {
        let mut choices = Vec::new();
        while let Some(line) = self.lines.front()
            && let Some((Bullet::Choice { is_sticky }, count, rest)) = bullets(line.text)
            && count == depth
            && let Some(line) = self.next()
        {
            choices.push(self.choice(line, is_sticky, rest));
        }
        choices
    }

    fn choice(&mut self, line: Line<'a>, is_sticky: bool, text: &'a str) -> Choice<'a> {
        let at = line.at;
        let index = *self.choices;
        *self.choices += 1;
        let (label, mut text) = label(text);
        let mut all_conditions = Vec::new();
        let mut comments = line.comments;
        let mut problem = line
            .is_split
            .then_some("Put the comment on a line of its own.");
        loop {
            let (conditions, rest) = conditions(text);
            all_conditions.extend(conditions);
            text = rest;
            // The rest of a choice can be on the lines after its conditions.
            let carries_on = rest.is_empty()
                && !all_conditions.is_empty()
                && self
                    .lines
                    .front()
                    .is_some_and(|line| bullets(line.text).is_none());
            if !carries_on {
                break;
            }
            let Some(line) = self.next() else { break };
            text = line.text;
            comments.extend(line.comments);
        }
        if unclosed(text).is_some() {
            self.close(text);
            problem = Some("Put what's in these braces on one line.");
            text = "";
        }
        let (shared, bracketed) = text.split_at(find(text, |rest| rest.starts_with('[')));
        let (offered, said) = match bracketed.strip_prefix('[') {
            None => (None, ""),
            Some(rest) => {
                let (offered, said) = rest.split_at(find(rest, |rest| rest.starts_with(']')));
                if said.is_empty() {
                    problem = Some("This `[` has no `]`.");
                }
                (Some(content(offered)), said.trim_prefix(']'))
            }
        };
        let mut body = Vec::new();
        self.open_levels += 1;
        let depth = bullets(line.text).map_or(1, |(_, count, _)| count);
        self.level(depth + 1, &mut body);
        self.open_levels -= 1;
        Choice {
            index,
            at,
            last: self.last.unwrap_or(at),
            comments,
            is_sticky,
            label,
            conditions: all_conditions,
            shared: content(shared),
            offered,
            said: content(said),
            problem,
            body,
        }
    }

    pub(super) fn line(&mut self, line: Line<'a>, items: &mut Vec<Item<'a>>) {
        let at = line.at;
        if line.is_split {
            let detail = "Put the comment on a line of its own.";
            items.push(Item::unsupported(at, detail));
            return;
        }
        let comments = line.comments.into_iter();
        items.extend(comments.map(|comment| Item::on(at, ItemKind::Comment(comment))));
        if line.text.is_empty() {
            return;
        }
        if let Some(start) = unclosed(line.text) {
            let kind = if start == 0 {
                self.block(at, &line.text[1..])
            } else {
                self.close(line.text);
                ItemKind::Unsupported {
                    detail: "Put what's in these braces on one line.".into(),
                    ends: false,
                }
            };
            items.push(Item {
                at,
                last: self.last.unwrap_or(at),
                kind,
            });
            return;
        }
        items.extend(self.one_line(at, line.text));
    }

    /// Skips to the end of braces that `text` leaves open.
    fn close(&mut self, text: &'a str) {
        if let Some(start) = unclosed(text) {
            self.enclosed(&text[start + 1..]);
        }
    }

    /// An item that's all on one line, unless it does nothing.
    fn one_line(&mut self, at: SourceLine<'a>, text: &'a str) -> Option<Item<'a>> {
        match silent(text) {
            Some(kind) => Some(Item::on(at, kind)),
            None => self.text(at, text),
        }
    }

    fn text(&mut self, at: SourceLine<'a>, text: &'a str) -> Option<Item<'a>> {
        if let Some((inner, "")) = braced(text)
            && let Braced::Either {
                condition,
                met,
                otherwise,
            } = read_braces(inner)
        {
            let is_empty = met.trim().is_empty() && otherwise.is_none();
            if condition == "false" && is_empty {
                return None;
            }
            let target = met.trim().strip_prefix("->").map(str::trim);
            if condition == WAIT && target == Some("DONE") && otherwise.is_none() {
                return Some(Item::on(at, ItemKind::Wait));
            }
            if has_jump_or_tag_inside(text) {
                let mut branch = |asks, text: &'a str| {
                    let mut items = Vec::new();
                    self.line(Line::rest(at, text.trim()), &mut items);
                    Branch { at, asks, items }
                };
                let mut branches = vec![branch(Asks::Condition(condition), met)];
                branches.extend(otherwise.map(|text| branch(Asks::Nothing, text)));
                return Some(Item::on(at, ItemKind::Branches(branches)));
            }
        }
        let content: Content<'a> = content(text);
        Some(Item::on(at, ItemKind::Text(content)))
    }
}

/// What a line does when it shows no text of its own.
pub(super) fn silent(text: &str) -> Option<ItemKind<'_>> {
    let declared = |word| after_word(text, word);
    Some(if text.starts_with('#') {
        ItemKind::Tags(text)
    } else if let Some(logic) = text.strip_prefix('~') {
        ItemKind::Logic(logic.trim())
    } else if let Some(variable) = declared("VAR") {
        ItemKind::Variable(variable)
    } else if let Some(constant) = declared("CONST") {
        ItemKind::Constant(constant)
    } else if let Some(external) = declared("EXTERNAL") {
        ItemKind::External(external)
    } else if let Some(path) = declared("INCLUDE") {
        ItemKind::Include(path)
    } else if let Some(list) = declared("LIST") {
        ItemKind::List(list)
    } else if text.starts_with("TODO:") {
        ItemKind::Comment(text)
    } else if text.starts_with("<-") {
        ItemKind::Unsupported {
            detail: Advice::with(
                "Recite has no threads. Copy the thread's lines and choices here.",
                MigrationRemedy::Thread,
            ),
            ends: false,
        }
    } else {
        return None;
    })
}

impl<'a> Item<'a> {
    pub(super) const fn on(at: SourceLine<'a>, kind: ItemKind<'a>) -> Self {
        Self { at, last: at, kind }
    }

    fn unsupported(at: SourceLine<'a>, detail: &'static str) -> Self {
        Self::on(
            at,
            ItemKind::Unsupported {
                detail: detail.into(),
                ends: false,
            },
        )
    }
}
