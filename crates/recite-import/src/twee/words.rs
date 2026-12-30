//! What a passage's text says, as Recite writes it.
use std::borrow::Cow;

use super::TWEE;
use super::expression::Shown;
use super::story::Story;
use super::syntax::Asks;
use crate::guidance::Advice;
use crate::script::Tool;
use crate::script::expression::{Expression, Kind};
use crate::script::text::{AFTER_BACKSLASH, Tags, Text};
use crate::script::wording::{self, TOO_MANY};

#[derive(Clone)]
pub(super) enum Part<'a> {
    Text(String),
    LineBreak,
    Style { name: &'static str, opens: bool },
    Show(&'a str),
}

pub(super) type Piece<'a> = wording::Piece<Part<'a>, Asks<'a>>;

/// Where some text is, which decides what the names in it are.
#[derive(Clone, Copy)]
pub(super) struct Scope<'s, 'a> {
    pub(super) story: &'s Story<'a>,
    pub(super) title: &'s str,
}

pub(super) struct Words<'w, 's, 'a> {
    /// None where nothing says what the names in it are, so any expression is only a placeholder.
    pub(super) scope: Option<Scope<'s, 'a>>,
    pub(super) tags: &'w Tags<'w>,
    /// Whether a name and a colon at the start say who's speaking.
    pub(super) has_speaker: bool,
}

impl<'a> wording::Words<'a> for Words<'_, '_, 'a> {
    type Part = Part<'a>;
    type Condition = Asks<'a>;

    fn tool(&self) -> &'static Tool {
        &TWEE
    }

    fn text(&self, parts: &[Part<'a>]) -> Result<Option<Text>, Advice> {
        let mut writer = Writer::new(self.tags, parts);
        for part in parts {
            match part {
                Part::Text(text) => writer.plain(text),
                Part::LineBreak => writer.break_line(),
                Part::Style { name, opens } => writer.style(name, *opens),
                Part::Show(source) => match self.shown(source)? {
                    Shown::Text(text) => writer.plain(&text),
                    Shown::Variable(variable) => writer.show(&variable)?,
                },
            }
        }
        let mut text = writer.finish()?;
        if text.text.is_empty() {
            return Ok(None);
        }
        if self.has_speaker
            && let Some((name, said)) = speaker(&text.text, self.tags)
        {
            text.speaker = Some(name);
            text.text = said;
        }
        Ok(Some(text.checked(&TWEE)?))
    }

    fn condition(&self, asks: Asks<'a>) -> Result<Expression<'a>, Advice> {
        let Scope { story, title } = self.scope.ok_or(TOO_MANY)?;
        story.condition(title, asks)
    }

    fn kind(&self, variable: &str) -> Option<Kind> {
        self.scope?.story.kind(variable)
    }
}

impl<'a> Words<'_, '_, 'a> {
    fn shown(&self, source: &'a str) -> Result<Shown<'a>, Advice> {
        match self.scope {
            Some(Scope { story, title }) => story.shown(title, source),
            None => Ok(Shown::Variable("value".into())),
        }
    }
}

/// Writes text with its markup, and no more spaces than show.
struct Writer<'w> {
    tags: &'w Tags<'w>,
    /// All the text there is, for finding the markup that's written in it.
    line: String,
    text: Text,
    space: Option<char>,
    /// The styles for what comes next.
    wanted: Vec<&'static str>,
    /// The tags with no end yet.
    open: Vec<&'static str>,
    /// Whether a tag comes straight after a backslash.
    is_escaped: bool,
}

impl<'w> Writer<'w> {
    fn new(tags: &'w Tags<'w>, parts: &[Part<'_>]) -> Self {
        let texts = parts.iter().filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            _ => None,
        });
        Self {
            tags,
            line: texts.collect(),
            text: Text::default(),
            space: None,
            wanted: Vec::new(),
            open: Vec::new(),
            is_escaped: false,
        }
    }

    fn style(&mut self, name: &'static str, opens: bool) {
        if !opens {
            self.wanted.retain(|wanted| *wanted != name);
            return;
        }
        if self
            .tags
            .markup()
            .is_some_and(|markup| !markup.contains_key(name))
        {
            let loss = format!(
                "Your schema has no `[{name}]` tag, so this text is plain. To style it, add the \
                 tag and import the story again."
            );
            if !self.text.losses.contains(&loss) {
                self.text.losses.push(loss);
            }
        } else if !self.wanted.contains(&name) {
            self.wanted.push(name);
        }
    }

    /// Writes the space and tags that come before more text.
    fn start(&mut self) {
        let shared = self.open.iter().zip(&self.wanted);
        let shared = shared.take_while(|(open, wanted)| open == wanted).count();
        self.close(shared);
        if let Some(space) = self.space.take()
            && !self.text.text.is_empty()
        {
            self.text.text.push(space);
        }
        for name in &self.wanted[shared..] {
            self.is_escaped |= self.text.text.ends_with('\\');
            self.text.text.extend(["[", name, "]"]);
            self.open.push(name);
        }
    }

    /// Ends every tag that's more than `depth` tags deep.
    fn close(&mut self, depth: usize) {
        for name in self.open.drain(depth..).rev() {
            self.is_escaped |= self.text.text.ends_with('\\');
            self.text.text.extend(["[/", name, "]"]);
        }
    }

    fn plain(&mut self, plain: &str) {
        let mut rest = plain;
        while let Some(character) = rest.chars().next() {
            if matches!(character, ' ' | '\t' | '\n' | '\r') {
                self.space.get_or_insert(' ');
                rest = &rest[1..];
                continue;
            }
            self.start();
            // An export escapes brackets, whether or not they're markup.
            if let Some(tag) = self.tags.written(rest, &self.line) {
                self.text.text.push_str(tag);
                rest = &rest[tag.len()..];
            } else {
                self.tags.write_literal(&mut self.text.text, character);
                rest = &rest[character.len_utf8()..];
            }
        }
    }

    const fn break_line(&mut self) {
        self.space = Some('\n');
    }

    fn show(&mut self, variable: &str) -> Result<(), String> {
        self.start();
        self.text.show(variable)
    }

    fn finish(mut self) -> Result<Text, String> {
        self.close(0);
        if self.is_escaped {
            return Err(AFTER_BACKSLASH.to_owned());
        }
        Ok(self.text)
    }
}

/// The most words in the name of a speaker that no schema has.
const SPEAKER_WORDS: usize = 3;

/// Who says `text`, and what they say.
fn speaker(text: &str, tags: &Tags<'_>) -> Option<(String, String)> {
    let colon = text.find([':', '：'])?;
    let (before, after) = text.split_at(colon);
    let colon = after.chars().next()?;
    let mut said = after.trim_prefix(colon);
    let mut name = before;
    // The name can be bold, with or without its colon.
    if let Some((open, inner)) = name.strip_prefix('[').and_then(|name| name.split_once(']')) {
        let close = format!("[/{open}]");
        match inner.strip_suffix(&close) {
            Some(inner) => name = inner,
            None => {
                said = said.strip_prefix(&close)?;
                name = inner;
            }
        }
    }
    if colon == ':' && !said.starts_with([' ', '\n']) {
        return None;
    }
    let said = said.trim_start();
    is_speaker(name, said, tags).then(|| (written(name).into_owned(), said.to_owned()))
}

/// `name` without the escapes for its brackets.
fn written(name: &str) -> Cow<'_, str> {
    if name.contains('\\') {
        name.replace('\\', "").into()
    } else {
        name.into()
    }
}

fn is_speaker(name: &str, said: &str, tags: &Tags<'_>) -> bool {
    if let Some(schema) = tags.speakers() {
        let name = &*written(name);
        return schema
            .iter()
            .any(|(id, speaker)| id == name || speaker.display_name.as_deref() == Some(name));
    }
    let words = name.split(' ').collect::<Vec<_>>();
    let is_name = words.iter().all(|word| {
        let is_plain = |character: char| character.is_alphanumeric() || "'’-.".contains(character);
        let first = word.chars().next();
        let is_capital = words.len() == 1 || first.is_some_and(|first| !first.is_lowercase());
        first.is_some_and(char::is_alphabetic) && word.chars().all(is_plain) && is_capital
    });
    // What only shows a value, as `Gold: $gold` does, isn't speech.
    let mut depth = 0_usize;
    let has_words = said.chars().any(|character| {
        match character {
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => return depth == 0 && character.is_alphabetic(),
        }
        false
    });
    is_name && words.len() <= SPEAKER_WORDS && has_words
}
