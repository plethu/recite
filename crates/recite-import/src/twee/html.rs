//! HTML in a passage.
use super::reader::{Items, Reader};
use super::syntax::{Item, ItemKind, Link};
use crate::{MigrationRemedy, guidance::Advice};

/// The tags that show text the way a style does.
const STYLES: &[(&str, &str)] = &[
    ("b", "b"),
    ("strong", "b"),
    ("i", "i"),
    ("em", "i"),
    ("u", "u"),
    ("s", "s"),
    ("strike", "s"),
    ("del", "s"),
    ("sub", "sub"),
    ("sup", "sup"),
];

fn unsupported_tag(name: &str) -> Option<Advice> {
    Some(match name {
        "audio" | "canvas" | "img" | "svg" | "video" => Advice::with(
            format!("Recite only shows text. Show this `<{name}>` with an effect in your game."),
            MigrationRemedy::Media,
        ),
        "form" | "input" | "select" | "textarea" => Advice::with(
            format!(
                "Recite has no `<{name}>`. Ask for this in your game and show the answer with a placeholder."
            ),
            MigrationRemedy::Question,
        ),
        "button" | "embed" | "iframe" | "object" | "script" | "style" | "table" => {
            format!("Recite doesn't support `<{name}>`. Handle it in your game.").into()
        }
        _ => return None,
    })
}

/// The tags that text starts a new line around.
const BLOCKS: &[&str] = &[
    "article",
    "blockquote",
    "center",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "li",
    "ol",
    "p",
    "section",
    "ul",
];

const ENTITIES: &[(&str, &str)] = &[
    ("amp", "&"),
    ("apos", "'"),
    ("bull", "•"),
    ("copy", "©"),
    ("emsp", " "),
    ("ensp", " "),
    ("gt", ">"),
    ("hellip", "…"),
    ("laquo", "«"),
    ("ldquo", "“"),
    ("lsquo", "‘"),
    ("lt", "<"),
    ("mdash", "—"),
    ("middot", "·"),
    ("nbsp", "\u{a0}"),
    ("ndash", "–"),
    ("quot", "\""),
    ("raquo", "»"),
    ("rdquo", "”"),
    ("rsquo", "’"),
    ("shy", ""),
    ("times", "×"),
];

/// Shows as nothing. An export puts it between a variable and what follows.
pub(super) const ZERO_WIDTH_SPACE: char = '\u{200b}';

/// The text for the entity at the start of `text`, and how long that is.
pub(super) fn entity(text: &str) -> Option<(String, usize)> {
    let inner = text.strip_prefix('&')?;
    let is_name = |character: char| character.is_ascii_alphanumeric() || character == '#';
    let (name, after) = inner.split_at(inner.find(|character| !is_name(character))?);
    if !after.starts_with(';') {
        return None;
    }
    let len = name.len() + "&;".len();
    let Some(number) = name.strip_prefix('#') else {
        let (_, shown) = ENTITIES.iter().find(|(entity, _)| *entity == name)?;
        return Some(((*shown).to_owned(), len));
    };
    let number = match number.strip_prefix(['x', 'X']) {
        Some(digits) => u32::from_str_radix(digits, 16),
        None => number.parse(),
    };
    let character = char::from_u32(number.ok()?)?;
    let shown = Some(character).filter(|character| *character != ZERO_WIDTH_SPACE);
    Some((shown.map(String::from).unwrap_or_default(), len))
}

struct Tag<'a> {
    name: String,
    attributes: &'a str,
    closes: bool,
    len: usize,
}

impl<'a> Tag<'a> {
    fn read(text: &'a str) -> Option<Self> {
        let inner = text.strip_prefix('<')?;
        let closes = inner.starts_with('/');
        let inner = inner.trim_prefix('/');
        if !inner.starts_with(|character: char| character.is_ascii_alphabetic()) {
            return None;
        }
        let is_name = |character: char| character.is_ascii_alphanumeric() || character == '-';
        let name = &inner[..inner.find(|character| !is_name(character))?];
        let after = &inner[name.len()..];
        let mut quote = None;
        let end = after.char_indices().find_map(|(offset, character)| {
            match (quote, character) {
                (None, '>') => return Some(offset),
                (None, '"' | '\'') => quote = Some(character),
                (Some(open), _) if open == character => quote = None,
                _ => {}
            }
            None
        })?;
        Some(Self {
            name: name.to_ascii_lowercase(),
            attributes: after[..end].trim().trim_suffix('/').trim_end(),
            closes,
            len: text.len() - after.len() + end + 1,
        })
    }

    fn attribute(&self, name: &str) -> Option<&'a str> {
        let (_, after) = self.attributes.split_once(name)?;
        let value = after.strip_prefix('=')?;
        let quote = value
            .chars()
            .next()
            .filter(|quote| "\"'".contains(*quote))?;
        value[1..].split(quote).next()
    }

    /// How much of `after` there is before this tag is closed, and with what closes it.
    fn inner(&self, after: &str) -> Option<(usize, usize)> {
        let closes = |at: &usize| {
            let name = after.get(at + "</".len()..at + "</".len() + self.name.len());
            name.is_some_and(|name| name.eq_ignore_ascii_case(&self.name))
        };
        let end = after.match_indices("</").map(|(at, _)| at).find(closes)?;
        Some((end, end + after[end..].find('>')? + 1))
    }
}

pub(super) fn read<'a>(reader: &mut Reader<'a>, items: &mut Items<'a>) -> bool {
    let rest = reader.rest();
    let Some(tag) = Tag::read(rest) else {
        return false;
    };
    let at = reader.at();
    let after = &rest[tag.len..];
    let inner = || tag.inner(after);
    let name = tag.name.as_str();
    if let Some((_, style)) = STYLES.iter().find(|(own, _)| *own == name) {
        reader.turn(items, style, !tag.closes);
    } else if name == "br" {
        items.push(at, ItemKind::LineBreak);
    } else if name == "nowiki" && !tag.closes {
        let (end, len) = inner().unwrap_or((after.len(), after.len()));
        items.text(at, &after[..end]);
        reader.offset += len;
    } else if let Some(target) = tag.attribute("data-passage")
        && let Some((end, len)) = inner()
    {
        let link = Link {
            source: after[..end].trim(),
            label: reader.label(at, &after[..end]),
            target: target.into(),
            actions: Vec::new(),
            needs: None,
        };
        items.push(at, ItemKind::Link(link));
        reader.offset += len;
    } else if let Some(advice) = unsupported_tag(name) {
        if tag.closes {
            reader.offset += tag.len;
            return true;
        }
        reader.offset += tag.len + inner().map_or(0, |(_, len)| len);
        items.add(Item {
            at,
            last: reader.last(),
            kind: ItemKind::Unsupported(advice),
        });
        return true;
    } else {
        if !tag.closes && !tag.attributes.is_empty() {
            let detail = format!(
                "Recite leaves out `<{name}>` and its style. To style the text, use a markup tag."
            );
            reader.lose(at, detail);
        }
        if BLOCKS.contains(&name) {
            reader.new_line(at, items);
        }
    }
    reader.offset += tag.len;
    true
}
