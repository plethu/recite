//! Ink's choices as options, along with those that Ink offers at the same time.
use std::slice;

use super::convert::Converter;
use super::said::{ID, said};
use super::syntax::{Branch as InkBranch, Choice as InkChoice, Item, ItemKind};
use super::tags::hashtags;
use super::together::{After, offered_together, offers_choices, waits};
use crate::VariableAccess as Access;
use crate::script::expression::{Asks, Assignment, Expression, Literal, Question};
use crate::script::syntax::{
    Branch, Choice, Options, Problem, SourceLine, Statement, StatementKind,
};
use crate::script::text::Text;
use crate::script::wording::Wording;

/// How many words of a choice go in the name of what remembers it.
const NAMED_WORDS: usize = 4;

type Asked<'a> = Result<Expression<'a>, String>;

/// A choice, with the conditions of the braces it's in.
struct Offered<'i, 'a> {
    choice: &'i InkChoice<'a>,
    conditions: Vec<Asked<'a>>,
}

impl<'i, 'a> Offered<'i, 'a> {
    fn all(choices: &'i [InkChoice<'a>], conditions: &[Asked<'a>]) -> impl Iterator<Item = Self> {
        choices.iter().map(|choice| Self {
            choice,
            conditions: conditions.to_vec(),
        })
    }
}

impl<'a> Converter<'_, '_, 'a> {
    /// Converts the choices that `items` start with, and returns how many items they are.
    pub(super) fn offers(
        &mut self,
        items: &[Item<'a>],
        after: After,
        statements: &mut Vec<Statement<'a>>,
    ) -> usize {
        let Some(first) = items.first() else {
            return 0;
        };
        if let ItemKind::Branches(branches) = &first.kind
            && let Some(after) = waits(&items[1..], after)
        {
            statements.push(Statement {
                from: first.at,
                at: first.at,
                last: first.last,
                kind: StatementKind::If(self.branches(branches, <[Item<'_>]>::len, after)),
            });
            return 1;
        }
        let Some(count) = offered_together(items, after) else {
            let detail = "Ink offers these choices along with any after them. Put them all \
                          together, with a condition on each.";
            let count = match items.get(1).map(|item| &item.kind) {
                Some(ItemKind::Wait) => 2,
                _ => 1,
            };
            let held = self.held(first, detail.to_owned());
            statements.push(Statement {
                last: items[count - 1].last,
                ..held
            });
            return count;
        };
        let mut offered = Vec::new();
        // What's said between choices is converted together, as Ink can show it as one line.
        for items in items[..count].chunk_by(|a, b| !(offers_choices(a) || offers_choices(b))) {
            let item = &items[0];
            match &item.kind {
                ItemKind::Choices(choices) => offered.extend(Offered::all(choices, &[])),
                ItemKind::Branches(branches) if offers_choices(item) => {
                    let mut asked = branches.iter().filter_map(|branch| self.asked(branch.asks));
                    if let Some(detail) = asked.find_map(Result::err) {
                        statements.push(self.held(item, detail));
                        continue;
                    }
                    statements.extend(self.before_choices(item, branches));
                    self.guarded(branches, &mut offered);
                }
                _ => statements.append(&mut self.items(items, After::More)),
            }
        }
        let last = items[..count].last().map_or(first.last, |item| item.last);
        let after = waits(&items[count..], after).unwrap_or(After::More);
        self.options(first.at, last, &offered, after, statements);
        count
    }

    /// `item` as something to convert by hand, with the labels in it.
    fn held(&mut self, item: &Item<'a>, detail: String) -> Statement<'a> {
        let tagged = self.first_tag();
        let has_run_on = self.shared.has_run_on;
        let loss_count = self.shared.losses.len();
        let branch = Branch {
            at: item.at,
            condition: Some(Err(detail)),
            body: self.items(slice::from_ref(item), After::End),
        };
        self.shared.has_run_on = has_run_on;
        self.shared.losses.truncate(loss_count);
        Statement {
            from: self.start(tagged, item.at),
            at: item.at,
            last: item.last,
            kind: StatementKind::If(vec![branch]),
        }
    }

    /// What `branches` say before their choices, which Ink shows before it offers any.
    fn before_choices(
        &mut self,
        item: &Item<'a>,
        branches: &[InkBranch<'a>],
    ) -> Option<Statement<'a>> {
        let count = |items: &[Item<'_>]| {
            let items = items.iter();
            items.take_while(|item| !offers_choices(item)).count()
        };
        let branches = self.branches(branches, count, After::More);
        let is_silent = branches.iter().all(|branch| branch.body.is_empty());
        (!is_silent).then_some(Statement {
            from: item.at,
            at: item.at,
            last: item.last,
            kind: StatementKind::If(branches),
        })
    }

    /// Adds the choices in `branches`, each with the conditions of the branch it's in.
    fn guarded<'i>(&self, branches: &'i [InkBranch<'a>], offered: &mut Vec<Offered<'i, 'a>>) {
        let mut before: Vec<Asked<'a>> = Vec::new();
        for branch in branches {
            let asked = self.asked(branch.asks);
            let conditions = before.iter().chain(&asked).cloned().collect::<Vec<_>>();
            for item in &branch.items {
                if let ItemKind::Choices(choices) = &item.kind {
                    offered.extend(Offered::all(choices, &conditions));
                }
            }
            before.extend(asked.map(|asked| asked.map(Expression::negated)));
        }
    }

    fn options(
        &mut self,
        at: SourceLine<'a>,
        last: SourceLine<'a>,
        offered: &[Offered<'_, 'a>],
        after: After,
        statements: &mut Vec<Statement<'a>>,
    ) {
        self.leave_out_waiting();
        let (fallbacks, offered) = offered
            .iter()
            .partition::<Vec<_>, _>(|offer| offer.choice.is_fallback());
        let mut conditions = Vec::with_capacity(offered.len());
        let mut choices = Vec::with_capacity(offered.len());
        for offer in offered {
            let (condition, choice) = self.choice(offer, after);
            conditions.push(condition);
            choices.push(choice);
        }
        let options = Statement {
            from: at,
            at,
            last,
            kind: StatementKind::Options(Options {
                choices,
                can_be_passed: false,
            }),
        };
        // They can only all be unavailable when each has a condition.
        let conditions = conditions.into_iter().collect::<Option<Vec<_>>>();
        if fallbacks.is_empty() && (after != After::Wait || conditions.is_none()) {
            statements.push(options);
            return;
        }
        let is_needed = conditions.is_some();
        let mut branches = match conditions {
            None => {
                statements.push(options);
                Vec::new()
            }
            Some(conditions) if conditions.is_empty() => Vec::new(),
            Some(conditions) => vec![Branch {
                at,
                condition: Some(combined(conditions, Expression::Any)),
                body: vec![options],
            }],
        };
        let mut can_play = is_needed;
        for offer in fallbacks {
            let choice = offer.choice;
            if !can_play {
                let detail = "Another choice is always available here, so nothing leads to this \
                              one and it's left out.";
                self.shared.losses.push(Problem::new(choice.at, detail));
                continue;
            }
            let (condition, mut body) = self.once(offer);
            body.append(&mut self.body(choice, after));
            can_play = condition.is_some();
            branches.push(Branch {
                at: choice.at,
                condition,
                body,
            });
        }
        if is_needed && can_play && after != After::Wait {
            branches.push(Branch {
                at,
                condition: None,
                body: vec![Statement::on(last, StatementKind::Stop)],
            });
        }
        if !branches.is_empty() {
            statements.push(Statement {
                from: at,
                at,
                last,
                kind: StatementKind::If(branches),
            });
        }
    }

    /// When a choice is available, and what remembers that it's chosen.
    fn once(&mut self, offer: &Offered<'_, 'a>) -> (Option<Asked<'a>>, Vec<Statement<'a>>) {
        let choice = offer.choice;
        let own = choice.conditions.iter();
        let own = own.map(|source| self.expressions().condition(source));
        let mut conditions = offer
            .conditions
            .iter()
            .cloned()
            .chain(own)
            .collect::<Vec<_>>();
        let title = choice.label.map(|label| self.scope.label(label));
        let mut body = title.map_or_else(Vec::new, |title| self.arrive(choice.at, &title));
        if !choice.is_sticky && self.shared.repeated.contains(&choice.index) {
            let (picked, is_new) = self.picked(choice);
            let asks = if self.shared.story.visits.counts(&picked) {
                Asks::Compares(Access::Over, Literal::Number("0".to_owned()))
            } else {
                Asks::IsTrue
            };
            let variable = picked.clone().into();
            conditions.push(Ok(
                Expression::Variable(Question { variable, asks }).negated()
            ));
            if is_new {
                let set = Ok((picked.into(), Assignment::Set(Literal::Boolean(true))));
                body.push(Statement::on(choice.at, StatementKind::Set(set)));
            }
        }
        let condition = (!conditions.is_empty()).then(|| combined(conditions, Expression::All));
        (condition, body)
    }

    /// `offer` as an option, with a copy of its condition.
    fn choice(&mut self, offer: &Offered<'_, 'a>, after: After) -> (Option<Asked<'a>>, Choice<'a>) {
        let choice = offer.choice;
        let (condition, mut body) = self.once(offer);
        let offered = choice.offered.unwrap_or_default();
        let shown = self.choice_text(&[choice.shared.text, offered.text]);
        let mut tags = hashtags(choice.shared.tags);
        let shared_tags = tags.len();
        tags.extend(hashtags(offered.tags));
        let says = !(choice.shared.text.is_empty() && choice.said.text.is_empty());
        let mut said_tags = hashtags(choice.said.tags);
        let echoes = says
            && !self.is_jumped_to(choice)
            && (said_tags.is_empty() || said_tags == tags)
            && match (
                &shown,
                self.words()
                    .read_all(&[choice.shared.text, choice.said.text]),
            ) {
                (Ok(shown), Ok(Wording::Always(said))) => *shown == said,
                _ => false,
            };
        if says && !echoes {
            said_tags.splice(0..0, tags[..shared_tags].iter().cloned());
            said_tags.retain(|tag| tag.key != ID || !tags.contains(tag));
            let line = self.line(
                choice.at,
                &[choice.shared.text, choice.said.text],
                said_tags,
            );
            body.push(line);
        }
        if says {
            self.runs_on(choice.at, choice.divert());
        }
        body.append(&mut self.body(choice, after));
        let option = Choice {
            comments: choice.comments.clone(),
            at: choice.at,
            last: choice.last,
            said: match choice.problem {
                Some(problem) => Err(problem.to_owned()),
                None => Ok(said(shown, condition.clone(), tags)),
            },
            echoes,
            body,
        };
        (condition, option)
    }

    fn is_jumped_to(&self, choice: &InkChoice<'_>) -> bool {
        let title = choice.label.map(|label| self.scope.label(label));
        title.is_some_and(|title| self.shared.jumped_to.contains(&title))
    }

    /// The variable that remembers whether `choice` was chosen, and whether it's only for that.
    fn picked(&mut self, choice: &InkChoice<'a>) -> (String, bool) {
        if let Some(label) = choice.label
            && let title = self.scope.label(label)
            && let Some(variable) = self.shared.story.visits.variable(&title)
        {
            return (variable.to_owned(), false);
        }
        let offered = choice.offered.unwrap_or_default();
        let words = [choice.shared.text, offered.text].join(" ");
        let words = words
            .split(|character: char| !(character.is_alphanumeric() || character == '\''))
            .filter(|word| !word.is_empty())
            .take(NAMED_WORDS)
            .map(|word| word.replace('\'', "").to_lowercase());
        let name = match choice.label {
            Some(label) => label.to_owned(),
            None => words.collect::<Vec<_>>().join("_"),
        };
        let name = if name.is_empty() { "choice" } else { &name };
        (
            self.shared.taken.claim_like(&format!("picked_{name}")),
            true,
        )
    }

    fn choice_text(&self, texts: &[&'a str]) -> Result<Text, String> {
        match self.words().read_all(texts)? {
            Wording::Always(text) => Ok(text),
            Wording::Nothing => Err("This has no text.".to_owned()),
            Wording::Either { .. } => Err(
                "A choice in Recite can't have a condition in its text. Write a choice for each \
                 case."
                    .to_owned(),
            ),
        }
    }

    /// What follows `choice` once it's chosen, apart from what it says itself.
    fn body(&mut self, choice: &InkChoice<'a>, after: After) -> Vec<Statement<'a>> {
        let divert = choice.divert();
        let mut body = divert.map_or_else(Vec::new, |divert| vec![self.divert(choice.at, divert)]);
        let after = match after {
            After::More => After::More,
            // Ink has already waited.
            After::End | After::Wait => After::End,
        };
        body.append(&mut self.items(&choice.body, after));
        self.leave_out_waiting();
        body
    }
}

/// One condition for all of `conditions`, which `join` puts together.
fn combined<'a>(
    all: Vec<Asked<'a>>,
    join: impl FnOnce(Vec<Expression<'a>>) -> Expression<'a>,
) -> Asked<'a> {
    let mut conditions = Vec::with_capacity(all.len());
    for condition in all {
        if !conditions.contains(&condition) {
            conditions.push(condition);
        }
    }
    if conditions.len() == 1 {
        return conditions.remove(0);
    }
    let conditions = conditions.into_iter().collect::<Result<_, _>>();
    conditions.map(join)
}
