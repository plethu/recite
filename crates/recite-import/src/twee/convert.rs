//! What's in a passage as the statements of a script.
use std::borrow::Cow;

use super::format::Format;
use super::links::Offer;
use super::sentence::{ends_apart, pieces};
use super::syntax::{Asks, Branch as TweeBranch, Item, ItemKind};
use super::words::{Scope, Words};
use crate::script::expression::Expression;
use crate::script::syntax::{Branch, Effect, Problem, Said, Statement, StatementKind};
use crate::script::text::{Tags, Text};
use crate::script::wording::{Words as _, worded};

pub(super) struct Converter<'c, 's, 'a> {
    pub(super) scope: Scope<'s, 'a>,
    tags: &'c Tags<'c>,
    pub(super) losses: Vec<Problem<'a>>,
    /// The links to offer at the end.
    pub(super) offers: Vec<Offer<'a>>,
    /// What has to be true for the items being read to show.
    pub(super) conditions: Vec<Expression<'a>>,
    /// Each variable that's changed so far.
    pub(super) changed: Vec<Cow<'a, str>>,
}

fn said<'a>(text: Result<Text, String>) -> Said<'a> {
    Said {
        text: text.map_err(Into::into),
        condition: None,
        id: None,
        hashtags: Vec::new(),
    }
}

/// Whether what `item` shows can change.
fn reads(item: &Item<'_>) -> bool {
    matches!(item.kind, ItemKind::Show(_) | ItemKind::If(_))
}

impl<'c, 's, 'a> Converter<'c, 's, 'a> {
    pub(super) const fn new(scope: Scope<'s, 'a>, tags: &'c Tags<'c>) -> Self {
        Self {
            scope,
            tags,
            losses: Vec::new(),
            offers: Vec::new(),
            conditions: Vec::new(),
            changed: Vec::new(),
        }
    }

    pub(super) const fn words(&self, has_speaker: bool) -> Words<'c, 's, 'a> {
        Words {
            scope: Some(self.scope),
            tags: self.tags,
            has_speaker,
        }
    }

    fn is_exported(&self) -> bool {
        self.scope.story.format == Format::Recite
    }

    pub(super) fn asked(&self, asks: Asks<'a>) -> Option<Result<Expression<'a>, String>> {
        if asks == Asks::Nothing {
            return None;
        }
        Some(self.scope.story.condition(self.scope.title, asks))
    }

    /// What `convert` gives, for items that don't always play with the ones around them.
    pub(super) fn apart<T>(&mut self, convert: impl FnOnce(&mut Self) -> T) -> T {
        let offers = std::mem::take(&mut self.offers);
        let conditions = std::mem::take(&mut self.conditions);
        let converted = convert(self);
        self.offers = offers;
        self.conditions = conditions;
        converted
    }

    /// Items that the player picks a link after.
    pub(super) fn passage(&mut self, items: &[Item<'a>]) -> Vec<Statement<'a>> {
        if self.is_exported() {
            return self.items(items);
        }
        self.apart(|converter| {
            if let Some((before, item, branches)) = choosing(items) {
                let mut statements = converter.items(before);
                // Nothing after the links plays, so only comments are left.
                for item in &items[before.len() + 1..] {
                    if let ItemKind::Comment(comment) = item.kind {
                        statements.push(Statement::of_comment(item.at, comment));
                    }
                }
                let branches = converter.branches(branches, Self::passage);
                statements.push(Statement {
                    last: item.last,
                    ..Statement::on(item.at, StatementKind::If(branches))
                });
                return statements;
            }
            let mut statements = converter.items(items);
            let offers = std::mem::take(&mut converter.offers);
            statements.extend(converter.offered(offers));
            statements
        })
    }

    pub(super) fn items(&mut self, items: &[Item<'a>]) -> Vec<Statement<'a>> {
        let mut statements = Vec::new();
        for row in items.split(|item| matches!(item.kind, ItemKind::Break)) {
            if !row.iter().all(Item::is_blank) {
                self.row(row, &mut statements);
            }
        }
        statements
    }

    /// What's on one line of the passage.
    fn row(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
        for item in items {
            if let ItemKind::Comment(comment) = item.kind {
                statements.push(Statement::of_comment(item.at, comment));
            }
        }
        let (Some(first), Some(last)) = (items.first(), items.last()) else {
            return;
        };
        let unsupported = items.iter().find_map(|item| match &item.kind {
            ItemKind::Unsupported(detail) => Some(detail),
            _ => None,
        });
        if let Some(detail) = unsupported {
            let kind = StatementKind::Unsupported {
                detail: detail.clone(),
                ends: false,
            };
            statements.push(Statement {
                last: last.last,
                ..Statement::on(first.at, kind)
            });
            return;
        }
        let is_alone = |item: &Item<'a>| {
            let is_other = |other: &Item<'a>| !std::ptr::eq(item, other) && !other.is_blank();
            !items.iter().any(is_other)
        };
        let mut start = 0;
        for (index, item) in items.iter().enumerate() {
            let ItemKind::If(branches) = &item.kind else {
                continue;
            };
            // Two branches can be a plural, and more than that have no limit on their own.
            if item.is_inline() && !(branches.len() > 2 && is_alone(item)) {
                continue;
            }
            self.segment(&items[start..index], statements);
            start = index + 1;
            self.beside(item, items);
            self.block(item, branches, statements);
        }
        self.segment(&items[start..], statements);
    }

    /// Reports text that's on the same line as the `if` at `item`.
    fn beside(&mut self, item: &Item<'a>, items: &[Item<'a>]) {
        let says = |item: &Item<'_>| match &item.kind {
            ItemKind::Text(text) => text.contains(char::is_alphanumeric),
            ItemKind::Show(_) => true,
            _ => false,
        };
        let ItemKind::If(branches) = &item.kind else {
            return;
        };
        let mut inside = branches.iter().flat_map(|branch| &branch.items);
        if items.iter().any(says) && inside.any(says) {
            let detail = "Recite shows the text in this condition on a line of its own. To keep \
                          it in the sentence, write the whole sentence for each case.";
            self.losses.push(Problem::new(item.at, detail));
        }
    }

    /// An `if` with more than a line of text in it.
    fn block(
        &mut self,
        item: &Item<'a>,
        branches: &[TweeBranch<'a>],
        statements: &mut Vec<Statement<'a>>,
    ) {
        let is_readable =
            |branch: &TweeBranch<'a>| !matches!(self.asked(branch.asks), Some(Err(_)));
        let is_read = branches.iter().all(is_readable);
        let branches = if is_read {
            if !self.is_exported() {
                self.gather(std::slice::from_ref(item));
            }
            let offers = std::mem::take(&mut self.offers);
            let branches = self.branches(branches, |converter, items| {
                converter.apart(|converter| converter.items(items))
            });
            self.offers = offers;
            branches
        } else {
            // All of it is left to convert.
            self.branches(branches, |_, _| Vec::new())
        };
        if is_read && branches.iter().all(|branch| branch.body.is_empty()) {
            return;
        }
        statements.push(Statement {
            last: item.last,
            ..Statement::on(item.at, StatementKind::If(branches))
        });
    }

    fn branches(
        &mut self,
        branches: &[TweeBranch<'a>],
        mut convert: impl FnMut(&mut Self, &[Item<'a>]) -> Vec<Statement<'a>>,
    ) -> Vec<Branch<'a>> {
        let branches = branches.iter().map(|branch| Branch {
            at: branch.at,
            condition: self.asked(branch.asks).map(|condition| {
                condition.map_err(|detail| {
                    crate::guidance::Advice::with(detail, crate::MigrationRemedy::Calculation)
                })
            }),
            body: convert(self, &branch.items),
        });
        branches.collect()
    }

    /// Part of a line, with nothing in it that has a line of its own.
    fn segment(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
        let mut after = Vec::new();
        let mut changed = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let (earlier, later) = items.split_at(index);
            let kind = match &item.kind {
                ItemKind::Logic(source) => self.scope.story.logic(self.scope.title, source),
                ItemKind::Effect(effect) => StatementKind::Effect(Effect::clone(effect)),
                ItemKind::GoTo(target) => {
                    after.push(Statement::on(item.at, self.goes(target)));
                    break;
                }
                ItemKind::Stop => StatementKind::Stop,
                _ => continue,
            };
            let kind = if earlier.iter().any(reads) && later.iter().any(reads) {
                let detail = "This changes a value partway through a line. Put it on a line of \
                              its own.";
                StatementKind::Unsupported {
                    detail: detail.into(),
                    ends: false,
                }
            } else {
                kind
            };
            let changes = match &kind {
                StatementKind::Set(Ok((variable, _))) => Some(variable.clone()),
                _ => None,
            };
            let statement = Statement::on(item.at, kind);
            if later.iter().any(reads) || earlier.iter().all(Item::is_blank) {
                self.changed.extend(changes);
                statements.push(statement);
            } else {
                changed.extend(changes);
                after.push(statement);
            }
        }
        self.text(items, statements);
        self.changed.append(&mut changed);
        statements.append(&mut after);
    }

    /// What `items` say, and the links in them.
    fn text(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
        let Some(at) = items
            .iter()
            .find(|item| !item.is_blank())
            .map(|item| item.at)
        else {
            return;
        };
        if self.is_exported() {
            self.exported(items, statements);
        }
        let words = self.words(true);
        match pieces(items).and_then(|pieces| words.wording(pieces)) {
            Ok(wording) => {
                statements.extend(worded(at, wording, &mut |text| said(Ok(text))));
                if !self.is_exported() {
                    self.gather(items);
                }
            }
            Err(detail) => {
                let last = items.last().map_or(at, |item| item.last);
                let kind = StatementKind::Line(said(Err(detail)).into());
                statements.push(Statement {
                    last,
                    ..Statement::on(at, kind)
                });
            }
        }
    }

    /// The links that `items` are, which an export puts where the choices were.
    fn exported(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
        for item in items {
            let ItemKind::Link(link) = &item.kind else {
                continue;
            };
            let offer = self.exported_offer(item, link);
            let offered = self.offered(vec![offer]);
            if let Some(Statement {
                kind: StatementKind::Options(group),
                last,
                ..
            }) = statements.last_mut()
                && let Some(Statement {
                    kind: StatementKind::Options(mut added),
                    ..
                }) = offered
            {
                group.choices.append(&mut added.choices);
                *last = item.last;
            } else {
                statements.extend(offered);
            }
        }
    }
}

/// The `if` that `items` end with, when all the links are in it, and what's before it.
fn choosing<'i, 'a>(
    items: &'i [Item<'a>],
) -> Option<(&'i [Item<'a>], &'i Item<'a>, &'i [TweeBranch<'a>])> {
    let is_nothing = |item: &Item<'_>| item.is_blank() || matches!(item.kind, ItemKind::Comment(_));
    let last = items.iter().rposition(|item| !is_nothing(item))?;
    let (before, item) = (&items[..last], &items[last]);
    let ItemKind::If(branches) = &item.kind else {
        return None;
    };
    let is_apart = item.offers()
        && !before.iter().any(Item::offers)
        && (!item.is_inline() || ends_apart(before));
    is_apart.then_some((before, item, branches))
}
