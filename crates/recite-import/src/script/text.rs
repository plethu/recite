//! What a line says, as Recite writes it.
use std::collections::BTreeMap;
use std::iter;

use recite_core::ast::PLURAL_COUNT_BINDING;
use recite_core::lexical::{PlaceholderSuggestion, is_placeholder_name, suggest_placeholder_name};
use recite_core::markup::{DeclaredTags, is_tag, is_tag_name_char};
use recite_core::schema::{MarkupDefinition, ProjectSchema, SpeakerDefinition};

use super::Tool;

/// Recite reads a backslash before a bracket as an escape, and has no escape for the backslash.
pub(crate) const AFTER_BACKSLASH: &str =
    "In Recite, a `\\` can't come straight before a variable or a tag. Put a space between them.";

/// A line's text without its speaker.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Text {
    pub(crate) speaker: Option<String>,
    pub(crate) text: String,
    pub(crate) plural: Option<Plural>,
    /// The variables it shows, in order.
    pub(crate) variables: Vec<String>,
    /// What Recite can't show the same way.
    pub(crate) losses: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Plural {
    pub(crate) text: String,
    pub(crate) count: String,
}

impl Text {
    /// Adds a placeholder for `variable`.
    pub(crate) fn show(&mut self, variable: &str) -> Result<(), String> {
        if self.text.ends_with('\\') {
            return Err(AFTER_BACKSLASH.to_owned());
        }
        self.text.extend(["{", &placeholder(variable)?, "}"]);
        if !self.shows(variable) {
            self.variables.push(variable.to_owned());
        }
        Ok(())
    }

    pub(crate) fn shows(&self, variable: &str) -> bool {
        self.variables.iter().any(|shown| shown == variable)
    }

    /// This, unless Recite can't have it.
    pub(crate) fn checked(self, tool: &Tool) -> Result<Self, String> {
        if let Some(plural) = &self.plural
            && placeholder(&plural.count)? != PLURAL_COUNT_BINDING
        {
            for variable in &self.variables {
                if placeholder(variable)? == PLURAL_COUNT_BINDING {
                    return Err(format!(
                        "In a plural line, Recite calls the count `{PLURAL_COUNT_BINDING}`, so it \
                         can't show {} too.",
                        tool.variable(variable)
                    ));
                }
            }
        }
        for shown in iter::once(&self.text).chain(self.plural.as_ref().map(|plural| &plural.text)) {
            if shown.is_empty() {
                return Err("This has no text.".to_owned());
            }
            // Recite has no escape for these at the start of a line.
            if shown.starts_with(['>', '?', '!', ':', '#', '|']) || shown.starts_with("->") {
                let start = shown.chars().take(1).collect::<String>();
                return Err(format!(
                    "A line's text in Recite can't start with `{start}`. Start it with something \
                     else."
                ));
            }
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum TagKind {
    Open,
    Close,
    /// Opens and closes at once.
    Empty,
}

/// The tags a project can use.
#[derive(Default)]
pub(crate) struct Tags<'a> {
    schema: Option<&'a ProjectSchema>,
    declared: DeclaredTags,
}

impl<'a> Tags<'a> {
    pub(crate) fn new(schema: Option<&'a ProjectSchema>) -> Self {
        Self {
            schema,
            declared: schema.map(DeclaredTags::from).unwrap_or_default(),
        }
    }

    pub(crate) const fn has_schema(&self) -> bool {
        self.schema.is_some()
    }

    /// Without a schema, Ink and Twine brackets need no backslashes.
    /// The player would see them in the dialogue.
    pub(crate) fn write_literal(&self, text: &mut String, character: char) {
        if !self.has_schema() && matches!(character, '[' | ']') {
            text.push(character);
        } else {
            shown(text, character);
        }
    }

    /// The tags that the project's schema has, if it has one.
    pub(crate) fn markup(&self) -> Option<&'a BTreeMap<String, MarkupDefinition>> {
        self.schema.map(|schema| &schema.markup)
    }

    /// The speakers that the project's schema has, if it has one.
    pub(crate) fn speakers(&self) -> Option<&'a BTreeMap<String, SpeakerDefinition>> {
        self.schema.map(|schema| &schema.speakers)
    }

    /// The markup tag at the start of `text`, for a tool that has none of its own. It's one of the
    /// project's, or without a schema, one that `line` both opens and closes.
    pub(crate) fn written<'t>(&self, text: &'t str, line: &str) -> Option<&'t str> {
        let inner = text.strip_prefix('[')?;
        let tag = &text[..text.find(']')? + 1];
        let inner = inner.trim_start_matches('/');
        let end = inner.find(|character| !is_tag_name_char(character))?;
        let name = &inner[..end];
        let is_known = match self.markup() {
            Some(markup) => markup.contains_key(name),
            None => {
                let opens = [']', ' ', '='].map(|end| format!("[{name}{end}"));
                name.is_ascii()
                    && !name.is_empty()
                    && line.contains(&format!("[/{name}]"))
                    && opens.iter().any(|open| line.contains(open.as_str()))
            }
        };
        is_known.then_some(tag)
    }

    /// Why Recite can't have a tag called `name`.
    pub(crate) fn problem(&self, name: &str, kind: TagKind) -> Option<String> {
        if !is_tag(name, |name| self.declared.contains(name)) {
            return Some(format!(
                "Declare `[{name}]` in your schema. Otherwise, Recite reads it as text."
            ));
        }
        let Some(definition) = self.schema?.markup.get(name) else {
            return Some(format!(
                "Your schema has no `[{name}]` tag. Add it, or take it out here."
            ));
        };
        match (definition.requires_closing, kind) {
            (true, TagKind::Empty) => Some(format!(
                "Your schema says that `[{name}]` has text inside it. Close it with `[/{name}]`."
            )),
            (false, TagKind::Open | TagKind::Close) => Some(format!(
                "Your schema says that `[{name}]` has no text inside it. Write `[{name}/]`."
            )),
            _ => None,
        }
    }
}

/// What a placeholder that shows `variable` is called: `player_name` for `playerName`.
pub(crate) fn placeholder(variable: &str) -> Result<String, String> {
    if is_placeholder_name(variable) {
        return Ok(variable.to_owned());
    }
    match suggest_placeholder_name(&separate_words(variable)) {
        Some(
            PlaceholderSuggestion::Respelled(name) | PlaceholderSuggestion::LooksTheSame(name),
        ) => Ok(name),
        None => Err(format!(
            "Recite can't have a placeholder called `{variable}`. Rename the variable."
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
pub(crate) fn shown(text: &mut String, character: char) {
    if matches!(character, '{' | '}' | '[' | ']') {
        text.push('\\');
    }
    text.push(character);
}
