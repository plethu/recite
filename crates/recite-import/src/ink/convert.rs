//! Ink's knots and stitches as the nodes of a script.
use std::collections::BTreeSet;

use super::expression::{Expressions, not};
use super::story::{Scope, Story};
use super::syntax::{Asks, Branch as InkBranch, Content, Divert, Flow, Item, ItemKind};
use super::text::{Wording, Words, hashtags, is_joined};
use super::together::{After, offers_choices};
use crate::names::TakenNames;
use crate::script::expression::{Assignment, Expression, Literal};
use crate::script::syntax::{
    Branch, Hashtag, Header, Problem, Said, SourceLine, Statement, StatementKind,
};
use crate::script::text::{Tags, Text};

/// The tags that an export writes for what isn't metadata.
const ID: &str = "id";
const SPEAKER: &str = "speaker";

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
    pub(super) has_joined: bool,
}

pub(super) struct Converter<'c, 's, 'a> {
    pub(super) shared: &'c mut Shared<'s, 'a>,
    pub(super) scope: Scope<'a>,
    /// Tags on lines of their own, which go with the next line of text.
    waiting: Vec<(SourceLine<'a>, Hashtag<'a>)>,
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
        for (at, tag) in std::mem::take(&mut self.waiting) {
            self.left_out(at, &tag);
        }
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
        while let Some(item) = items.get(index) {
            let rest = &items[index..];
            let taken = if offers_choices(item) {
                self.offers(rest, after, &mut statements)
            } else if let count @ 2.. = joined(rest) {
                self.joined(&rest[..count], &mut statements);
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
            ItemKind::List(source) => {
                StatementKind::Declare(Err(format!("`LIST {source}` is left out.")))
            }
            ItemKind::Label(label) => {
                statements.append(&mut self.arrive(item.at, &self.scope.label(label)));
                return;
            }
            ItemKind::Branches(branches) => self.branches(branches, after),
            ItemKind::Unsupported { detail, ends } => {
                // It can say something, which the tags before it are for.
                self.waiting.clear();
                StatementKind::Unsupported {
                    detail: detail.clone(),
                    ends: *ends,
                }
            }
            ItemKind::Choices(_)
            | ItemKind::Wait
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

    pub(super) fn branches(
        &mut self,
        branches: &[InkBranch<'a>],
        after: After,
    ) -> StatementKind<'a> {
        let branches = branches.iter().map(|branch| Branch {
            at: branch.at,
            condition: self.asked(branch.asks),
            body: self.items(&branch.items, after),
        });
        StatementKind::If(branches.collect())
    }

    pub(super) fn asked(&self, asks: Asks<'a>) -> Option<Result<Expression<'a>, String>> {
        match asks {
            Asks::Condition(source) => Some(self.expressions().condition(source)),
            Asks::Case { subject, value } => Some(self.expressions().case(subject, value)),
            Asks::Nothing => None,
        }
    }

    /// Lines of text that Ink shows as one.
    fn joined(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
        let contents = items.iter().filter_map(|item| match &item.kind {
            ItemKind::Text(content) => Some(content),
            _ => None,
        });
        let contents = contents.collect::<Vec<_>>();
        let (Some(first), Some(last)) = (items.first(), items.last()) else {
            return;
        };
        let texts = contents.iter().map(|content| content.text);
        let tags = contents.iter().flat_map(|content| hashtags(content.tags));
        let line = self.line(first.at, &texts.collect::<Vec<_>>(), tags.collect());
        statements.push(Statement {
            last: last.last,
            ..line
        });
        let divert = contents.last().and_then(|content| content.divert);
        self.joins(last.at, divert);
        statements.extend(divert.map(|divert| self.divert(last.at, divert)));
    }

    /// A line of text, and where it goes next.
    fn content(
        &mut self,
        at: SourceLine<'a>,
        content: &Content<'a>,
        statements: &mut Vec<Statement<'a>>,
    ) {
        if !content.text.is_empty() {
            let tags = hashtags(content.tags);
            statements.push(self.line(at, &[content.text], tags));
            self.joins(at, content.divert);
        } else {
            let tags = hashtags(content.tags).into_iter();
            self.waiting.extend(tags.map(|tag| (at, tag)));
        }
        statements.extend(content.divert.map(|divert| self.divert(at, divert)));
    }

    /// Reports that Ink puts a line together with the one that its divert goes to.
    pub(super) fn joins(&mut self, at: SourceLine<'a>, divert: Option<Divert<'a>>) {
        if matches!(divert, Some(Divert::To(_))) && !self.shared.has_joined {
            self.shared.has_joined = true;
            let detail = "Ink shows a line that ends in a `->` together with the line it goes to. \
                          Recite shows them separately.";
            self.shared.losses.push(Problem::new(at, detail));
        }
    }

    pub(super) fn divert(&self, at: SourceLine<'a>, divert: Divert<'a>) -> Statement<'a> {
        let kind = match divert {
            Divert::End => StatementKind::Stop,
            Divert::Unsupported { detail, ends } => StatementKind::Unsupported {
                detail: detail.into(),
                ends,
            },
            Divert::To(target) if self.shared.story.is_variable(target) => {
                StatementKind::Unsupported {
                    detail: "Recite can't work out where to jump while it plays.".into(),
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

    /// What `texts` say, which follow each other on the line at `at`.
    pub(super) fn line(
        &mut self,
        at: SourceLine<'a>,
        texts: &[&'a str],
        tags: Vec<Hashtag<'a>>,
    ) -> Statement<'a> {
        let from = self.first_tag().unwrap_or(at);
        let waiting = std::mem::take(&mut self.waiting).into_iter();
        let tags = waiting.map(|(_, tag)| tag).chain(tags).collect();
        let first = texts.iter().find(|text| !text.is_empty());
        let last = texts.iter().rfind(|text| !text.is_empty());
        if first.is_some_and(|text| is_joined(text).0) || last.is_some_and(|text| is_joined(text).1)
        {
            let detail = "Ink joins two lines here with `<>`. Recite shows them separately.";
            self.shared.losses.push(Problem::new(at, detail));
        }
        let mut tags = tags;
        let statement = match self.words().wording(texts) {
            Ok(wording) => worded(at, wording, &mut tags),
            Err(problem) => Some(said_on(at, Err(problem), tags)),
        };
        Statement {
            from,
            // It can say nothing, whichever condition is met.
            ..statement.unwrap_or_else(|| Statement::on(at, StatementKind::If(Vec::new())))
        }
    }

    pub(super) fn words(&self) -> Words<'s, 's, 'a> {
        Words {
            expressions: Some(self.expressions()),
            tags: self.shared.tags,
        }
    }

    /// The first tag that's waiting for a line.
    pub(super) fn first_tag(&self) -> Option<SourceLine<'a>> {
        self.waiting.first().map(|(at, _)| *at)
    }

    /// The first line of a statement at `at`, which can have used the tags that were waiting.
    pub(super) fn start(
        &self,
        tagged: Option<SourceLine<'a>>,
        at: SourceLine<'a>,
    ) -> SourceLine<'a> {
        tagged.filter(|_| self.waiting.is_empty()).unwrap_or(at)
    }

    pub(super) fn left_out(&mut self, at: SourceLine<'a>, tag: &Hashtag<'a>) {
        let detail = format!("The tag `#{}` is left out.", tag.written);
        self.shared.losses.push(Problem::new(at, detail));
    }
}

/// How many of `items` are lines that Ink shows as one, from the first.
fn joined(items: &[Item<'_>]) -> usize {
    let texts = items.iter().map_while(|item| match &item.kind {
        ItemKind::Text(content) if !content.text.is_empty() => Some(content),
        _ => None,
    });
    let texts = texts.collect::<Vec<_>>();
    let pairs = texts.windows(2).take_while(|pair| {
        let is_joined = is_joined(pair[0].text).1 || is_joined(pair[1].text).0;
        is_joined && pair[0].divert.is_none()
    });
    let count = pairs.count() + 1;
    let joined = texts.iter().take(count);
    let tags = joined.flat_map(|content| hashtags(content.tags));
    if tags.filter(|tag| tag.key == ID).count() > 1 {
        return 1;
    }
    count
}

/// The line that `wording` is in each case. Only the first one has the ID in `tags`.
fn worded<'a>(
    at: SourceLine<'a>,
    wording: Wording<'a>,
    tags: &mut Vec<Hashtag<'a>>,
) -> Option<Statement<'a>> {
    let (condition, met, otherwise) = match wording {
        Wording::Nothing => return None,
        Wording::Always(text) => {
            let own = tags.clone();
            tags.retain(|tag| tag.key != ID);
            return Some(said_on(at, Ok(text), own));
        }
        Wording::Either {
            condition,
            met,
            otherwise,
        } => (condition, met, otherwise),
    };
    let met = worded(at, *met, tags);
    let otherwise = worded(at, *otherwise, tags);
    let branch = |condition: Option<Expression<'a>>, body| Branch {
        at,
        condition: condition.map(Ok),
        body: vec![body],
    };
    let branches = match (met, otherwise) {
        (None, None) => return None,
        (None, Some(otherwise)) => vec![branch(Some(not(condition)), otherwise)],
        (Some(met), None) => vec![branch(Some(condition), met)],
        (Some(met), Some(otherwise)) => {
            vec![branch(Some(condition), met), branch(None, otherwise)]
        }
    };
    Some(Statement::on(at, StatementKind::If(branches)))
}

fn said_on<'a>(
    at: SourceLine<'a>,
    text: Result<Text, String>,
    tags: Vec<Hashtag<'a>>,
) -> Statement<'a> {
    Statement::on(at, StatementKind::Line(said(text, None, tags)))
}

/// What a line or choice says, with its ID and speaker taken from its tags.
pub(super) fn said<'a>(
    mut text: Result<Text, String>,
    condition: Option<Result<Expression<'a>, String>>,
    tags: Vec<Hashtag<'a>>,
) -> Said<'a> {
    let mut id = None;
    let mut hashtags = Vec::with_capacity(tags.len());
    for tag in tags {
        match &*tag.key {
            ID if id.is_none() => id = Some(tag.value),
            SPEAKER => {
                if let Ok(text) = &mut text {
                    text.speaker = Some(tag.value.into_owned());
                }
            }
            _ => hashtags.push(tag),
        }
    }
    Said {
        text,
        condition,
        id,
        hashtags,
    }
}
