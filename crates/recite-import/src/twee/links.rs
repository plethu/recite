//! The links in a passage as choices.
use super::convert::Converter;
use super::sentence::pieces;
use super::syntax::{Item, ItemKind, Link};
use crate::script::expression::Expression;
use crate::script::syntax::{Choice, Options, Said, SourceLine, Statement, StatementKind};
use crate::script::text::Text;
use crate::script::wording::{Wording, Words as _};
use crate::{MigrationRemedy, guidance::Advice};

/// A link, and what has to be true for it to show.
pub(super) struct Offer<'a> {
    pub(super) at: SourceLine<'a>,
    last: SourceLine<'a>,
    said: Result<Text, String>,
    conditions: Vec<Expression<'a>>,
    body: Vec<Statement<'a>>,
    /// How many times the passage had changed a variable by the time it got here.
    changes: usize,
}

impl<'a> Converter<'_, '_, 'a> {
    /// Notes each link in `items`, to offer at the end of the passage.
    pub(super) fn gather(&mut self, items: &[Item<'a>]) {
        for item in items {
            match &item.kind {
                ItemKind::Link(link) => {
                    let offer = self.offer(item, link);
                    self.offers.push(offer);
                }
                ItemKind::If(branches) if item.offers() => {
                    let conditions = branches
                        .iter()
                        .map(|branch| self.asked(branch.asks))
                        .collect::<Vec<_>>();
                    let known = self.conditions.len();
                    for (branch, condition) in branches.iter().zip(conditions) {
                        let condition = condition.and_then(Result::ok);
                        self.conditions.extend(condition.clone());
                        self.gather(&branch.items);
                        if let Some(condition) = condition {
                            self.conditions.pop();
                            self.conditions.push(condition.negated());
                        }
                    }
                    self.conditions.truncate(known);
                }
                _ => {}
            }
        }
    }

    pub(super) fn offer(&mut self, item: &Item<'a>, link: &Link<'a>) -> Offer<'a> {
        let words = self.words(false);
        let wording = pieces(&link.label).and_then(|pieces| words.wording(pieces));
        let said = wording.and_then(|wording| match wording {
            Wording::Always(text) => Ok(text),
            Wording::Nothing => Err("This link has no text.".to_owned()),
            Wording::Either { .. } => Err(
                "A choice only has one text. Write a choice for each case, with a condition."
                    .to_owned(),
            ),
        });
        let changes = self.changed.len();
        let mut body = self.apart(|converter| converter.items(&link.actions));
        // Those only happen once it's picked.
        self.changed.truncate(changes);
        body.push(Statement::on(item.at, self.goes(&link.target)));
        Offer {
            at: item.at,
            last: item.last,
            said,
            conditions: self.conditions.clone(),
            body,
            changes,
        }
    }

    /// Where a link or macro goes.
    pub(super) fn goes(&self, target: &str) -> StatementKind<'a> {
        let story = self.scope.story;
        let detail = if story.is_end(target) {
            return StatementKind::Stop;
        } else if story.has(target) {
            return StatementKind::Jump(target.to_owned().into());
        } else if target.contains("://") {
            Advice::from("Recite can't open a web page. Do this in your game, with an effect.")
        } else if target.contains(['$', '(']) || target.starts_with('_') {
            Advice::with(
                "Recite can't work out where to jump. Write a choice for each passage this can go to, \
             with a condition for each.",
                MigrationRemedy::ComputedLink,
            )
        } else {
            return StatementKind::Jump(target.to_owned().into());
        };
        StatementKind::Unsupported { detail, ends: true }
    }

    /// The choices for `offers`, if there are any.
    pub(super) fn offered(&mut self, offers: Vec<Offer<'a>>) -> Option<Statement<'a>> {
        let (first, last) = (offers.first()?.at, offers.last()?.last);
        let choices = offers.into_iter().map(|offer| self.choice(offer));
        let options = Options {
            choices: choices.collect(),
            can_be_passed: false,
        };
        Some(Statement {
            last,
            ..Statement::on(first, StatementKind::Options(options))
        })
    }

    fn choice(&self, mut offer: Offer<'a>) -> Choice<'a> {
        let changed = &self.changed[offer.changes..];
        let mut is_changed = false;
        for condition in &offer.conditions {
            condition.visit(&mut |part| {
                if let Expression::Variable(question) = part {
                    is_changed |= changed.contains(&question.variable);
                }
            });
        }
        let condition = match offer.conditions.len() {
            0 => None,
            1 => offer.conditions.pop(),
            _ => Some(Expression::All(offer.conditions)),
        };
        let said = if is_changed {
            Err(
                "Recite offers choices at the end of a block, and by then this condition's \
                 variable has changed. Jump to another block before it changes, and offer the \
                 choice there."
                    .to_owned(),
            )
        } else {
            offer.said.map(|text| Said {
                text: Ok(text),
                condition: condition.map(Ok),
                id: None,
                hashtags: Vec::new(),
            })
        };
        Choice {
            comments: Vec::new(),
            at: offer.at,
            last: offer.last,
            said,
            echoes: false,
            body: offer.body,
        }
    }

    pub(super) fn exported_offer(&mut self, item: &Item<'a>, link: &Link<'a>) -> Offer<'a> {
        let condition = link.needs.and_then(|needs| self.asked(needs));
        let mut offer = self.offer(item, link);
        match condition {
            Some(Ok(condition)) => offer.conditions.push(condition),
            Some(Err(detail)) => offer.said = Err(detail),
            None => {}
        }
        offer
    }
}
