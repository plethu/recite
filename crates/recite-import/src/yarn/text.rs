//! What a Yarn line says, as Recite writes it.
use recite_core::ast::PLURAL_COUNT_BINDING;
use recite_core::lexical::{PlaceholderSuggestion, is_placeholder_name, suggest_placeholder_name};
use recite_core::markup::{DeclaredTags, is_tag};
use recite_core::schema::ProjectSchema;

use super::tags::{Tag, TagKind};
use super::units::{Unit, is_markup_escape, speaker, units};

/// A line's text without its speaker.
#[derive(Debug, Default, Eq, PartialEq)]
pub(super) struct Text {
    pub(super) speaker: Option<String>,
    pub(super) text: String,
    pub(super) plural: Option<Plural>,
    /// The variables it shows, in order.
    pub(super) variables: Vec<String>,
    /// What Recite can't show the same way.
    pub(super) losses: Vec<String>,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Plural {
    pub(super) text: String,
    pub(super) count: String,
}

/// The tags a project can use.
#[derive(Default)]
pub(super) struct Tags<'a> {
    schema: Option<&'a ProjectSchema>,
    declared: DeclaredTags,
}

impl<'a> Tags<'a> {
    pub(super) fn new(schema: Option<&'a ProjectSchema>) -> Self {
        Self {
            schema,
            declared: schema.map(DeclaredTags::from).unwrap_or_default(),
        }
    }

    /// Why Recite can't have a tag called `name`.
    fn problem(&self, name: &str, kind: TagKind) -> Option<String> {
        if !is_tag(name, |name| self.declared.contains(name)) {
            return Some(format!(
                "Recite reads `[{name}]` as text unless your schema declares that tag."
            ));
        }
        let Some(definition) = self.schema?.markup.get(name) else {
            return Some(format!("Your schema has no `[{name}]` tag."));
        };
        match (definition.requires_closing, kind) {
            (true, TagKind::Empty) => Some(format!(
                "Your schema says that `[{name}]` has text inside it."
            )),
            (false, TagKind::Open | TagKind::Close) => Some(format!(
                "Your schema says that `[{name}]` has no text inside it."
            )),
            _ => None,
        }
    }
}

pub(super) fn read(source: &str, tags: &Tags<'_>) -> Result<Text, String> {
    let units = units(source)?;
    let (speaker, units) = speaker(&units)?;
    let mut writer = Writer {
        tags,
        text: Text {
            speaker,
            ..Text::default()
        },
        plural: None,
        open_tags: Vec::new(),
    };
    writer.markup(units)?;
    let Writer {
        mut text,
        plural,
        open_tags,
        ..
    } = writer;
    if let Some(open) = open_tags.last()
        && tags.schema.is_some()
    {
        return Err(format!("This `[{open}]` has no `[/{open}]`."));
    }
    text.plural = plural.map(|plural| Plural {
        text: plural.text.trim().to_owned(),
        count: plural.count,
    });
    text.text = String::from(text.text.trim());
    if let Some(plural) = &text.plural
        && placeholder(&plural.count)? != PLURAL_COUNT_BINDING
    {
        for variable in &text.variables {
            if placeholder(variable)? == PLURAL_COUNT_BINDING {
                return Err(format!(
                    "In a plural line, Recite calls the count `{PLURAL_COUNT_BINDING}`, so it can't \
                     show `${variable}` too."
                ));
            }
        }
    }
    for shown in std::iter::once(&text.text).chain(text.plural.as_ref().map(|plural| &plural.text))
    {
        if shown.is_empty() {
            return Err("This has no text.".to_owned());
        }
        // Recite has no escape for these at the start of a line.
        if shown.starts_with(['>', '?', '!', ':', '#', '|']) || shown.starts_with("->") {
            let start = shown.chars().take(1).collect::<String>();
            return Err(format!("Recite can't start a line's text with `{start}`."));
        }
    }
    Ok(text)
}

/// The other form of a line, once it has a `[plural]`.
struct OtherForm {
    text: String,
    count: String,
}

struct Writer<'a> {
    tags: &'a Tags<'a>,
    text: Text,
    plural: Option<OtherForm>,
    open_tags: Vec<String>,
}

impl Writer<'_> {
    fn markup(&mut self, units: &[Unit]) -> Result<(), String> {
        let mut rest = units;
        while let Some((unit, after)) = rest.split_first() {
            rest = after;
            match unit {
                Unit::Character('\\') => match after.split_first() {
                    Some((Unit::Character(escaped), after)) if is_markup_escape(*escaped) => {
                        self.character(*escaped);
                        rest = after;
                    }
                    _ => self.character('\\'),
                },
                Unit::Character('[') => rest = self.tag(after)?,
                Unit::Character(character) => self.character(*character),
                Unit::Variable(name) => self.variable(name)?,
            }
        }
        Ok(())
    }

    fn write(&mut self, text: &str) {
        self.text.text.push_str(text);
        if let Some(plural) = &mut self.plural {
            plural.text.push_str(text);
        }
    }

    fn character(&mut self, character: char) {
        let mut text = String::new();
        shown(&mut text, character);
        self.write(&text);
    }

    fn variable(&mut self, name: &str) -> Result<(), String> {
        let shown = self.show(name)?;
        self.write(&shown);
        Ok(())
    }

    fn show(&mut self, variable: &str) -> Result<String, String> {
        let name = placeholder(variable)?;
        if !self.text.variables.iter().any(|known| known == variable) {
            self.text.variables.push(variable.to_owned());
        }
        Ok(format!("{{{name}}}"))
    }

    /// Reads the tag that `units` is inside, and returns what follows it.
    fn tag<'u>(&mut self, units: &'u [Unit]) -> Result<&'u [Unit], String> {
        let (tag, mut after) = Tag::read(units)?;
        let is_yarns_own = matches!(
            tag.name.as_str(),
            "" | "plural" | "nomarkup" | "select" | "ordinal" | "character"
        );
        if !is_yarns_own && let Some(problem) = self.tags.problem(&tag.name, tag.kind) {
            return Err(problem);
        }
        match (tag.name.as_str(), tag.kind) {
            ("", TagKind::Close) => {
                for name in std::mem::take(&mut self.open_tags).iter().rev() {
                    self.write(&format!("[/{name}]"));
                }
            }
            ("plural", TagKind::Empty) => self.plural(&tag)?,
            ("plural", _) => return Err("This `[plural]` has no `/` before its `]`.".to_owned()),
            ("nomarkup", TagKind::Open) => {
                let close = "[/nomarkup]"
                    .chars()
                    .map(Unit::Character)
                    .collect::<Vec<_>>();
                let end = after
                    .windows(close.len())
                    .position(|window| window == close)
                    .ok_or("This `[nomarkup]` has no `[/nomarkup]`.")?;
                for unit in &after[..end] {
                    match unit {
                        Unit::Character(character) => self.character(*character),
                        Unit::Variable(name) => self.variable(name)?,
                    }
                }
                after = &after[end + close.len()..];
            }
            (name @ ("select" | "ordinal" | "character"), _) => {
                return Err(format!("Recite has nothing like `[{name}]`."));
            }
            (name, TagKind::Close) => {
                if let Some(open) = self.open_tags.iter().rposition(|open| open == name) {
                    self.open_tags.remove(open);
                }
                self.write(&format!("[/{name}]"));
            }
            (name, kind) => {
                let mut keeps_space = false;
                let mut text = format!("[{name}");
                for (key, value) in &tag.properties {
                    if key == "trimwhitespace" {
                        keeps_space = plain(value).as_deref() == Some("false");
                        if kind == TagKind::Open && !keeps_space {
                            return Err("Recite can't leave out the space after a tag. Take out \
                                 `trimwhitespace`, and the space."
                                .to_owned());
                        }
                        continue;
                    }
                    let value = plain(value).ok_or_else(|| {
                        format!("The `[{name}]` tag can't have a variable in Recite.")
                    })?;
                    // Recite has no escape for these inside a tag.
                    if value.contains(['{', '}', '[', ']', '"', '\\']) {
                        return Err(format!("Recite can't have `{value}` in a tag."));
                    }
                    if key != name {
                        text.extend([" ", key]);
                    }
                    text.push('=');
                    if value.is_empty() || value.contains(char::is_whitespace) {
                        text.extend(["\"", &value, "\""]);
                    } else {
                        text.push_str(&value);
                    }
                }
                text.push(']');
                self.write(&text);
                if kind == TagKind::Open {
                    self.open_tags.push(name.to_owned());
                } else if !keeps_space
                    && let Some((Unit::Character(space), rest)) = after.split_first()
                    && space.is_whitespace()
                {
                    // Yarn drops one space after a tag that closes itself.
                    after = rest;
                }
            }
        }
        Ok(after)
    }

    fn plural(&mut self, tag: &Tag) -> Result<(), String> {
        if self.plural.is_some() {
            return Err("A line in Recite can only have one plural.".to_owned());
        }
        let property = |name: &str| {
            tag.properties
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_slice())
        };
        let count = match property("value").or(property("plural")) {
            Some([Unit::Variable(count)]) => count.clone(),
            _ => return Err("A plural in Recite needs a variable for its count.".to_owned()),
        };
        let other = property("other").ok_or("This plural has no `other`.")?;
        let one = property("one").unwrap_or(other);
        for (name, value) in &tag.properties {
            let is_category = matches!(name.as_str(), "zero" | "two" | "few" | "many");
            if is_category && value != other {
                self.text.losses.push(format!(
                    "The `{name}` text is left out. In Recite, a source line has one text for 1 \
                     and one for every other count."
                ));
            }
        }
        let one = self.form(one, &count)?;
        let other = self.form(other, &count)?;
        self.plural = Some(OtherForm {
            text: format!("{}{other}", self.text.text),
            count,
        });
        self.text.text.push_str(&one);
        Ok(())
    }

    fn form(&mut self, units: &[Unit], count: &str) -> Result<String, String> {
        let mut text = String::new();
        let mut rest = units;
        while let Some((unit, after)) = rest.split_first() {
            rest = after;
            match unit {
                Unit::Character('%') => text.push_str(&self.show(count)?),
                Unit::Character('\\') => match after.split_first() {
                    Some((Unit::Character(escaped), after)) if is_markup_escape(*escaped) => {
                        shown(&mut text, *escaped);
                        rest = after;
                    }
                    _ => shown(&mut text, '\\'),
                },
                Unit::Character(character) => shown(&mut text, *character),
                Unit::Variable(name) => text.push_str(&self.show(name)?),
            }
        }
        Ok(text)
    }
}

/// What a placeholder that shows `variable` is called: `player_name` for `playerName`.
pub(super) fn placeholder(variable: &str) -> Result<String, String> {
    if is_placeholder_name(variable) {
        return Ok(variable.to_owned());
    }
    match suggest_placeholder_name(&separate_words(variable)) {
        Some(
            PlaceholderSuggestion::Respelled(name) | PlaceholderSuggestion::LooksTheSame(name),
        ) => Ok(name),
        None => Err(format!(
            "Recite can't have a placeholder called `{variable}`."
        )),
    }
}

/// Puts `_` before each capital that starts a word.
fn separate_words(name: &str) -> String {
    let mut separated = String::with_capacity(name.len());
    let mut before = None;
    let mut characters = name.chars().peekable();
    while let Some(character) = characters.next() {
        let starts_word = character.is_uppercase()
            && before.is_some_and(|before: char| {
                before.is_lowercase()
                    || before.is_numeric()
                    || before.is_uppercase()
                        && characters.peek().is_some_and(|next| next.is_lowercase())
            });
        if starts_word {
            separated.push('_');
        }
        separated.push(character);
        before = Some(character);
    }
    separated
}

/// Writes one character of text, escaped where Recite would read a placeholder or tag.
fn shown(text: &mut String, character: char) {
    if matches!(character, '{' | '}' | '[' | ']') {
        text.push('\\');
    }
    text.push(character);
}

/// `units` as text, or `None` with a variable in them.
fn plain(units: &[Unit]) -> Option<String> {
    units
        .iter()
        .map(|unit| match unit {
            Unit::Character(character) => Some(*character),
            Unit::Variable(_) => None,
        })
        .collect()
}
