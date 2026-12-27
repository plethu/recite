//! What the lines of a story say.
use super::convert::Converter;
use super::expression::not;
use super::syntax::{Content, Divert, Item, ItemKind};
use super::text::{Wording, hashtags, is_joined};
use crate::script::expression::Expression;
use crate::script::syntax::{Branch, Hashtag, Problem, Said, SourceLine, Statement, StatementKind};
use crate::script::text::Text;

/// The tags that an export writes for what isn't metadata.
pub(super) const ID: &str = "id";
pub(super) const SPEAKER: &str = "speaker";

impl<'a> Converter<'_, '_, 'a> {
    /// Lines of text that Ink shows as one.
    pub(super) fn joined(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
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
    pub(super) fn content(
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
}

/// How many of `items` are lines that Ink shows as one, from the first.
pub(super) fn joined(items: &[Item<'_>]) -> usize {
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
    Statement::on(at, StatementKind::Line(said(text, None, tags).into()))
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
