//! What the lines of a story say.
use super::convert::Converter;
use super::syntax::{Content, Divert, Item, ItemKind};
use super::tags::hashtags;
use super::text::is_joined;
use crate::script::expression::Expression;
use crate::script::syntax::{Hashtag, Problem, Said, SourceLine, Statement, StatementKind};
use crate::script::text::Text;
use crate::script::wording::worded;

/// The tags that an export writes for what isn't metadata.
pub(super) const ID: &str = "id";
pub(super) const SPEAKER: &str = "speaker";

impl<'a> Converter<'_, '_, 'a> {
    /// Lines of text that Ink shows as one.
    pub(super) fn glued(&mut self, items: &[Item<'a>], statements: &mut Vec<Statement<'a>>) {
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
        self.runs_on(last.at, divert);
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
            self.runs_on(at, content.divert);
        } else {
            let tags = hashtags(content.tags).into_iter();
            self.waiting.extend(tags.map(|tag| (at, tag)));
        }
        statements.extend(content.divert.map(|divert| self.divert(at, divert)));
    }

    /// Reports that Ink puts a line together with the one that its divert goes to.
    pub(super) fn runs_on(&mut self, at: SourceLine<'a>, divert: Option<Divert<'a>>) {
        if matches!(divert, Some(Divert::To(_))) && !self.shared.has_run_on {
            self.shared.has_run_on = true;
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
        let mut tags = waiting.map(|(_, tag)| tag).chain(tags).collect::<Vec<_>>();
        let first = texts.iter().find(|text| !text.is_empty());
        let last = texts.iter().rfind(|text| !text.is_empty());
        if first.is_some_and(|text| is_joined(text).0) || last.is_some_and(|text| is_joined(text).1)
        {
            let detail = "Ink joins two lines here with `<>`. To keep them together, write them as one line.";
            self.shared.losses.push(Problem::new(at, detail));
        }
        let statement = match self.words().read_all(texts) {
            Ok(wording) => worded(at, wording, &mut |text| {
                let own = tags.clone();
                // Only the first version has the ID.
                tags.retain(|tag| tag.key != ID);
                said(Ok(text), None, own)
            }),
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
pub(super) fn glued<'a>(items: &[Item<'a>]) -> usize {
    let text = |item: &Item<'a>| match item.kind {
        ItemKind::Text(content) if !content.text.is_empty() => Some(content),
        _ => None,
    };
    let ids = |content: &Content<'_>| {
        let tags = hashtags(content.tags);
        tags.iter().filter(|tag| tag.key == ID).count()
    };
    let mut texts = items.iter().map_while(text);
    let Some(mut before) = texts.next() else {
        return 1;
    };
    let mut count = 1;
    let mut id_count = ids(&before);
    for content in texts {
        let is_glued = is_joined(before.text).1 || is_joined(content.text).0;
        if !is_glued || before.divert.is_some() {
            break;
        }
        id_count += ids(&content);
        if id_count > 1 {
            return 1;
        }
        count += 1;
        before = content;
    }
    count
}

fn said_on<'a>(
    at: SourceLine<'a>,
    text: Result<Text, crate::guidance::Advice>,
    tags: Vec<Hashtag<'a>>,
) -> Statement<'a> {
    Statement::on(at, StatementKind::Line(said(text, None, tags).into()))
}

/// What a line or choice says, with its ID and speaker taken from its tags.
pub(super) fn said<'a>(
    mut text: Result<Text, crate::guidance::Advice>,
    condition: Option<Result<Expression<'a>, crate::guidance::Advice>>,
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
