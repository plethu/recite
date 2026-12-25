//! Dialogue text as Yarn Spinner reads it, first as Yarn source and then as Yarn markup.
use std::ops::Range;

use recite_core::escaped_literal;

use super::plurals::Categories;
use super::tags::Tag;

/// What Yarn Spinner can't carry from a text, with where it is in the text.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Loss {
    pub(super) kind: LossKind,
    pub(super) bytes: Range<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LossKind {
    LineBreak,
    TagAttributes,
    TagInPlural,
    TagWithoutStart,
    PercentInPlural,
    BackslashInPlural,
}

impl LossKind {
    pub(super) const fn detail(self) -> &'static str {
        match self {
            Self::LineBreak => {
                "A line break became a space. Yarn Spinner lines can't have line breaks."
            }
            Self::TagAttributes => {
                "Only this tag's name is kept. Yarn Spinner can't read what follows it."
            }
            Self::TagInPlural => {
                "This tag is left out. Yarn Spinner can't have tags inside a plural line."
            }
            Self::TagWithoutStart => {
                "This closing tag is left out. Yarn Spinner can't read one that nothing opens."
            }
            Self::PercentInPlural => "`%` in a plural line becomes the count in Yarn Spinner.",
            Self::BackslashInPlural => {
                "This backslash is left out. Yarn Spinner can't have one in a plural line."
            }
        }
    }
}

/// Where a text is written, which decides what needs an escape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Place {
    /// After a speaker's name, whose colon is the only one Yarn looks for.
    Spoken,
    /// Without a speaker, so the first colon would make one.
    Unspoken,
}

/// How a project's names are written.
pub(super) trait Project {
    fn declares_tag(&self, name: &str) -> bool;
    fn tag(&mut self, name: &str) -> String;
    /// The expression that reads placeholder `name`.
    fn placeholder(&mut self, name: &str) -> String;
}

pub(super) struct Written {
    pub(super) text: String,
    pub(super) losses: Vec<Loss>,
}

/// `text` as the text of a line or option.
pub(super) fn line(text: &str, place: Place, project: &mut impl Project) -> Written {
    let mut writer = Writer::new(place, project);
    let statement = ["->", "=>", "==="]
        .iter()
        .any(|marker| text.starts_with(marker));
    let mut rest = text;
    if statement && place == Place::Unspoken {
        // Yarn has no escape for these, but an expression's text is never read as a marker.
        writer.text.extend(["{\"", &text[..1], "\"}"]);
        rest = &text[1..];
    }
    writer.pieces(rest, text.len() - rest.len(), None);
    writer.finish()
}

pub(super) struct WrittenPlural {
    pub(super) text: String,
    /// What each form loses.
    pub(super) losses: Vec<Vec<Loss>>,
}

/// The forms of a plural line as Yarn's `[plural]`, chosen by `count`.
pub(super) fn plural(
    count: &str,
    forms: &[&str],
    categories: &Categories,
    place: Place,
    project: &mut impl Project,
) -> WrittenPlural {
    let forms = forms
        .iter()
        .map(|form| {
            let mut writer = Writer::new(place, project);
            writer.pieces(form, 0, Some(Quoted));
            writer.finish()
        })
        .collect::<Vec<_>>();
    let mut text = format!("[plural value={{{count}}}");
    for (category, form) in categories.iter() {
        if let Some(form) = form.pick(&forms) {
            text.extend([" ", category, "=\"", &form.text, "\""]);
        }
    }
    text.push_str("/]");
    WrittenPlural {
        text,
        losses: forms.into_iter().map(|form| form.losses).collect(),
    }
}

/// A speaker's name as the prefix of their line.
pub(super) fn speaker(name: &str) -> String {
    let mut text = String::new();
    for character in name.chars() {
        let character = if character == '\n' { ' ' } else { character };
        shown(&mut text, character, Place::Unspoken);
    }
    text.push_str(": ");
    text
}

/// Inside a quoted property of a tag.
#[derive(Clone, Copy)]
struct Quoted;

struct Writer<'a, P> {
    place: Place,
    project: &'a mut P,
    text: String,
    losses: Vec<Loss>,
    /// The tags waiting for their closing tag.
    open_tags: Vec<String>,
}

impl<'a, P: Project> Writer<'a, P> {
    fn new(place: Place, project: &'a mut P) -> Self {
        Self {
            place,
            project,
            text: String::new(),
            losses: Vec::new(),
            open_tags: Vec::new(),
        }
    }

    fn finish(self) -> Written {
        Written {
            text: self.text,
            losses: self.losses,
        }
    }

    /// Writes `source`, which starts `offset` bytes into the text.
    fn pieces(&mut self, source: &str, offset: usize, quoted: Option<Quoted>) {
        let mut at = 0;
        while let Some(character) = source[at..].chars().next() {
            let rest = &source[at..];
            let mut taken = character.len_utf8();
            let mut write = character;
            if let Some(escaped) = escaped_literal(rest) {
                taken += escaped.len_utf8();
                write = escaped;
            } else if character == '{'
                && let Some(end) = rest.find('}')
            {
                let expression = self.project.placeholder(&rest[1..end]);
                self.text.extend(["{", &expression, "}"]);
                at += end + 1;
                continue;
            } else if let Some(tag) = Tag::at(rest, |name| self.project.declares_tag(name)) {
                let range = offset + at..offset + at + tag.len;
                match quoted {
                    Some(Quoted) => self.lose(LossKind::TagInPlural, range),
                    None => self.tag(&tag, &source[at + tag.len..], range),
                }
                at += tag.len;
                continue;
            }
            let range = offset + at..offset + at + taken;
            match quoted {
                Some(Quoted) => self.quoted(write, range),
                None => self.character(write, range),
            }
            at += taken;
        }
    }

    fn lose(&mut self, kind: LossKind, bytes: Range<usize>) {
        self.losses.push(Loss { kind, bytes });
    }

    fn character(&mut self, character: char, range: Range<usize>) {
        match character {
            '\n' => {
                self.lose(LossKind::LineBreak, range);
                self.text.push(' ');
            }
            _ => shown(&mut self.text, character, self.place),
        }
    }

    fn quoted(&mut self, character: char, range: Range<usize>) {
        match character {
            '\n' => {
                self.lose(LossKind::LineBreak, range);
                self.text.push(' ');
            }
            // Yarn's source reads `\\` as the one backslash its markup needs before a quote.
            '"' => self.text.push_str(r#"\\""#),
            '\\' => self.lose(LossKind::BackslashInPlural, range),
            '%' => {
                self.lose(LossKind::PercentInPlural, range);
                self.text.push(character);
            }
            _ => literal(&mut self.text, character, self.place),
        }
    }

    fn tag(&mut self, tag: &Tag<'_>, after: &str, range: Range<usize>) {
        if tag.closes {
            let open = self.open_tags.iter().rposition(|open| open == tag.name);
            let Some(open) = open else {
                self.lose(LossKind::TagWithoutStart, range);
                return;
            };
            self.open_tags.remove(open);
        }
        let name = self.project.tag(tag.name);
        if tag.closes {
            self.text.extend(["[/", &name, "]"]);
            return;
        }
        self.text.extend(["[", &name]);
        match tag.properties() {
            Some(properties) => {
                for character in properties.chars() {
                    literal(&mut self.text, character, Place::Spoken);
                }
            }
            None => self.lose(LossKind::TagAttributes, range),
        }
        let declared = |name: &str| self.project.declares_tag(name);
        if tag.is_closed_in(after, declared) {
            self.open_tags.push(tag.name.to_owned());
            self.text.push(']');
        } else if is_space_next(after, declared) {
            // Yarn drops a space after a tag like this one unless it's told not to.
            self.text.push_str(" trimwhitespace=false/]");
        } else {
            self.text.push_str("/]");
        }
    }
}

/// Whether the text `after` a tag starts with a space, once any tags before it are skipped.
fn is_space_next(mut after: &str, declared: impl Fn(&str) -> bool) -> bool {
    while let Some(tag) = Tag::at(after, &declared) {
        after = &after[tag.len..];
    }
    after.starts_with(char::is_whitespace)
}

/// A backslash of the text in Yarn's source.
const BACKSLASH: &str = r"\\";

/// Writes one character of text outside a plural, where markup needs its brackets escaped.
fn shown(text: &mut String, character: char, place: Place) {
    if matches!(character, '[' | ']') {
        text.push('\\');
        text.push(character);
    } else {
        literal(text, character, place);
    }
}

/// Writes one character of text, escaped for Yarn's source.
fn literal(text: &mut String, character: char, place: Place) {
    let escaped = match character {
        '\\' | '{' | '}' | '#' => true,
        // Yarn reads `//` as a comment and `<<` as a command.
        '/' | '<' => text.ends_with(character),
        // Markup reads a backslash and a colon as a colon.
        ':' => place == Place::Unspoken || text.ends_with(BACKSLASH),
        _ => false,
    };
    if escaped {
        text.push('\\');
    }
    text.push(character);
}
