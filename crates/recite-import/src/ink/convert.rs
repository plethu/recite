//! Ink's knots and stitches as the nodes of a script.
use crate::{MigrationRemedy, guidance::Advice};
use std::collections::BTreeSet;

use super::expression::Expressions;
use super::said::{ID, SPEAKER, glued};
use super::story::{Scope, Story};
use super::syntax::{Asks, Divert, Flow, Item, ItemKind};
use super::tags::{Waiting, hashtags};
use super::text::Words;
use super::together::{After, offers_choices};
use crate::names::TakenNames;
use crate::script::expression::{Assignment, Expression, Literal};
use crate::script::syntax::{Header, Problem, SourceLine, Statement, StatementKind};
use crate::script::text::Tags;

/// What's the same all through a story.
pub(super) struct Shared<'s, 'a> {
    pub(super) story: &'s Story<'a>,
    pub(super) tags: &'s Tags<'s>,
    /// The choices that can be offered again once they're chosen.
    pub(super) repeated: &'s BTreeSet<usize>,
    /// The titles that something jumps to.
    pub(super) jumped_to: &'s BTreeSet<String>,
    pub(super) taken: &'s mut TakenNames,
    pub(super) losses: Vec<Problem<'a>>,
    /// Whether anything was said about a line that runs into the one it jumps to.
    pub(super) has_run_on: bool,
}

pub(super) struct Converter<'c, 's, 'a> {
    pub(super) shared: &'c mut Shared<'s, 'a>,
    pub(super) scope: Scope<'a>,
    /// Tags on lines of their own, which go with the next line of text.
    pub(super) waiting: Vec<Waiting<'a>>,
}

impl<'s, 'a> Converter<'_, 's, 'a> {
    pub(super) const fn new<'c>(
        shared: &'c mut Shared<'s, 'a>,
        scope: Scope<'a>,
    ) -> Converter<'c, 's, 'a> {
        Converter {
            shared,
            scope,
            waiting: Vec::new(),
        }
    }

    pub(super) fn expressions(&self) -> Expressions<'s, 'a> {
        Expressions {
            story: self.shared.story,
            scope: self.scope,
        }
    }

    /// The headers and body of a knot or stitch at `at`.
    pub(super) fn flow(
        &mut self,
        at: SourceLine<'a>,
        flow: &Flow<'a>,
    ) -> (Vec<Header<'a>>, Vec<Statement<'a>>) {
        let mut headers = Vec::new();
        let tags = flow
            .items
            .iter()
            .take_while(|item| matches!(item.kind, ItemKind::Tags(_) | ItemKind::Comment(_)));
        let start = tags.clone().count();
        let mut statements = Vec::new();
        for item in tags {
            match item.kind {
                ItemKind::Tags(source) => {
                    for tag in hashtags(source) {
                        if matches!(&*tag.key, ID | SPEAKER) {
                            self.waiting.push((item.at, tag));
                        } else {
                            headers.push(Header {
                                key: tag.key,
                                value: tag.value,
                                at: item.at,
                            });
                        }
                    }
                }
                ItemKind::Comment(comment) => {
                    statements.push(Statement::of_comment(item.at, comment));
                }
                _ => {}
            }
        }
        statements.extend(self.visited(at, &self.scope.title()));
        statements.append(&mut self.items(&flow.items[start..], After::End));
        self.leave_out_waiting();
        (headers, statements)
    }

    /// What the label or choice called `title` starts with.
    pub(super) fn arrive(&self, at: SourceLine<'a>, title: &str) -> Vec<Statement<'a>> {
        let mut statements = Vec::new();
        if self.shared.jumped_to.contains(title) {
            let target = self.shared.story.visits.target(&self.scope.title(), title);
            if target != title {
                let kind = StatementKind::Jump(target.to_owned().into());
                statements.push(Statement::on(at, kind));
            }
            let kind = StatementKind::Label(title.to_owned().into());
            statements.push(Statement::on(at, kind));
        }
        statements.extend(self.visited(at, title));
        statements
    }

    /// What remembers that the part called `title` has started.
    pub(super) fn visited(&self, at: SourceLine<'a>, title: &str) -> Vec<Statement<'a>> {
        let mut statements = Vec::new();
        for start in self.shared.story.visits.starting(title) {
            let assignment = if start.counts {
                Assignment::Change("1".to_owned())
            } else {
                Assignment::Set(Literal::Boolean(true))
            };
            let set = Ok((start.variable.clone().into(), assignment));
            statements.push(Statement::on(at, StatementKind::Set(set)));
            let again = start.again.clone();
            let again = again.map(|title| StatementKind::Label(title.into()));
            statements.extend(again.map(|kind| Statement::on(at, kind)));
        }
        statements
    }

    pub(super) fn items(&mut self, items: &[Item<'a>], after: After) -> Vec<Statement<'a>> {
        let mut statements = Vec::with_capacity(items.len());
        let mut index = 0;
        let mut has_offered = false;
        while let Some(item) = items.get(index) {
            let rest = &items[index..];
            let taken = if offers_choices(item) {
                has_offered = true;
                self.offers(rest, after, &mut statements)
            } else if has_offered && matches!(item.kind, ItemKind::Wait) {
                1
            } else if let count @ 2.. = glued(rest) {
                self.glued(&rest[..count], &mut statements);
                count
            } else {
                let after = if rest.len() == 1 { after } else { After::More };
                self.item(item, after, &mut statements);
                1
            };
            index += taken;
        }
        statements
    }

    fn item(&mut self, item: &Item<'a>, after: After, statements: &mut Vec<Statement<'a>>) {
        let tagged = self.first_tag();
        let kind = match &item.kind {
            ItemKind::Comment(comment) => StatementKind::Comment(comment),
            ItemKind::Tags(source) => {
                let tags = hashtags(source).into_iter();
                self.waiting.extend(tags.map(|tag| (item.at, tag)));
                return;
            }
            ItemKind::Text(content) => {
                self.content(item.at, content, statements);
                return;
            }
            ItemKind::Logic(source) => {
                let kinds = self.expressions().logic(source).into_iter();
                statements.extend(kinds.map(|kind| Statement::on(item.at, kind)));
                return;
            }
            ItemKind::Variable(source) => {
                StatementKind::Declare(self.expressions().declaration(source))
            }
            ItemKind::List(source) => StatementKind::Declare(Err(format!(
                "Recite has no lists. Store `LIST {source}` in your game."
            ))),
            ItemKind::Label(label) => {
                statements.append(&mut self.arrive(item.at, &self.scope.label(label)));
                return;
            }
            ItemKind::Branches(branches) => {
                StatementKind::If(self.branches(branches, <[Item<'_>]>::len, after))
            }
            ItemKind::Unsupported { detail, ends } => {
                // It can say something, which the tags before it are for.
                self.waiting.clear();
                StatementKind::Unsupported {
                    detail: detail.clone(),
                    ends: *ends,
                }
            }
            ItemKind::Wait => StatementKind::Unsupported {
                detail: "Recite can't count choices. Put them all in one group instead.".into(),
                ends: false,
            },
            ItemKind::Choices(_)
            | ItemKind::Constant(_)
            | ItemKind::External(_)
            | ItemKind::Include(_) => return,
        };
        statements.push(Statement {
            from: self.start(tagged, item.at),
            at: item.at,
            last: item.last,
            kind,
        });
    }

    pub(super) fn asked(&self, asks: Asks<'a>) -> Option<Result<Expression<'a>, Advice>> {
        let condition = match asks {
            Asks::Condition(source) => self.expressions().condition(source),
            Asks::Case { subject, value } => self.expressions().case(subject, value),
            Asks::Nothing => return None,
        };
        Some(condition.map_err(|detail| Advice::with(detail, MigrationRemedy::Calculation)))
    }

    pub(super) fn divert(&self, at: SourceLine<'a>, divert: Divert<'a>) -> Statement<'a> {
        let kind = match divert {
            Divert::End => StatementKind::Stop,
            Divert::Unsupported {
                detail,
                ends,
                remedy,
            } => StatementKind::Unsupported {
                detail: Advice {
                    detail: detail.into(),
                    remedy,
                },
                ends,
            },
            Divert::To(target) if self.shared.story.is_variable(target) => {
                StatementKind::Unsupported {
                    detail: Advice::with(
                        "Recite can't jump to a variable. Write a jump to each knot it can go \
                             to, with a condition for each.",
                        MigrationRemedy::ComputedJump,
                    ),
                    ends: true,
                }
            }
            Divert::To(target) => {
                let title = self.shared.story.target(self.scope, target);
                StatementKind::Jump(title.unwrap_or(target).to_owned().into())
            }
        };
        Statement::on(at, kind)
    }

    pub(super) fn words(&self) -> Words<'s, 's, 'a> {
        Words {
            expressions: Some(self.expressions()),
            tags: self.shared.tags,
        }
    }
}
