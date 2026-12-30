//! What a Yarn line says, as Recite writes it.
use super::YARN;
use super::tags::Tag;
use super::units::{Unit, is_markup_escape, speaker, units};
use crate::script::text::{Plural, TagKind, Tags, Text, placeholder, shown};

pub(super) fn read(source: &str, tags: &Tags<'_>) -> Result<Text, crate::guidance::Advice> {
    let units = units(source)?;
    let (speaker, text) = speaker(&units)?;
    Ok(write(speaker, text, None, tags)?.checked(&YARN)?)
}

/// What `units` say for the counts that a language puts in `category`, without a speaker's name.
pub(super) fn read_category(
    units: &[Unit],
    category: &'static str,
    tags: &Tags<'_>,
) -> Result<Text, String> {
    write(None, units, Some(category), tags)
}

fn write(
    speaker: Option<String>,
    units: &[Unit],
    category: Option<&'static str>,
    tags: &Tags<'_>,
) -> Result<Text, String> {
    let mut writer = Writer {
        tags,
        category,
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
        && tags.has_schema()
    {
        return Err(format!("This `[{open}]` has no `[/{open}]`."));
    }
    text.plural = plural.map(|plural| Plural {
        text: plural.text.trim().to_owned(),
        count: plural.count,
    });
    text.text = String::from(text.text.trim());
    Ok(text)
}

/// The other form of a line, once it has a `[plural]`.
struct OtherForm {
    text: String,
    count: String,
}

struct Writer<'a> {
    tags: &'a Tags<'a>,
    /// The one plural text to write, or none to write a source line's two.
    category: Option<&'static str>,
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
            ("character", _) => {
                return Err(
                    "Recite has no `[character]`. Write the speaker's name and a colon at \
                     the start of the line."
                        .to_owned(),
                );
            }
            ("select", _) => {
                return Err(
                    "Recite has no `[select]`. Write a line for each case, with a condition."
                        .to_owned(),
                );
            }
            ("ordinal", _) => {
                return Err(
                    "Recite has no `[ordinal]`. Work out the text in your game, and show \
                     it with a variable."
                        .to_owned(),
                );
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
                        format!(
                            "Recite can't use a variable in `[{name}]`. Write a line for \
                             each value, with a condition."
                        )
                    })?;
                    // Recite has no escape for these inside a tag.
                    if value.contains(['{', '}', '[', ']', '"', '\\']) {
                        return Err(format!(
                            "Recite can't have `{value}` in a tag. Take out any brackets, \
                             braces, quotation marks and backslashes."
                        ));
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
            return Err(
                "A line in Recite can only have one plural. Split it into two lines.".to_owned(),
            );
        }
        let property = |name: &str| {
            tag.properties
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_slice())
        };
        let count = match property("value").or(property("plural")) {
            Some([Unit::Variable(count)]) => count.clone(),
            _ => {
                return Err(
                    "Use a variable for a plural's count in Recite, such as `value={$loaves}`."
                        .to_owned(),
                );
            }
        };
        let other = property("other").ok_or("This plural has no `other`.")?;
        if let Some(category) = self.category {
            let text = self.form(property(category).unwrap_or(other), &count)?;
            self.write(&text);
            self.plural = Some(OtherForm {
                text: self.text.text.clone(),
                count,
            });
            return Ok(());
        }
        let one = property("one").unwrap_or(other);
        for (name, value) in &tag.properties {
            let is_category = matches!(name.as_str(), "zero" | "two" | "few" | "many");
            if is_category && value != other {
                self.text.losses.push(format!(
                    "Recite leaves out the `{name}` text. A source line in Recite has one text for \
                     1 and one for every other count."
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
