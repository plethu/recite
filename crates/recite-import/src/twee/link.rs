//! Links in double brackets.
use super::format::Format;
use super::reader::{Items, Reader};
use super::syntax::{Item, ItemKind, Link};
use crate::{MigrationRemedy, guidance::Advice};

/// How SugarCube's images start.
const IMAGES: [&str; 3] = ["[img[", "[<img[", "[>img["];

const NOT_TEXT: &str = "Recite only shows text. Show this picture with an effect, such as \
                        `! immediate show_picture(\"door\")`.";

/// A link's text and the passage it goes to.
fn parts(format: Format, inner: &str) -> (&str, &str) {
    let (text, target) = match format {
        Format::Harlowe => inner
            .rsplit_once("->")
            .or_else(|| inner.split_once("<-").map(|(target, text)| (text, target)))
            .or_else(|| inner.split_once('|')),
        Format::SugarCube | Format::Recite | Format::Other => {
            let marks = ["->", "<-", "|"];
            let first = marks
                .iter()
                .filter_map(|mark| Some((inner.find(mark)?, *mark)));
            first.min().map(|(at, mark)| {
                let (before, after) = (&inner[..at], &inner[at + mark.len()..]);
                if mark == "<-" {
                    (after, before)
                } else {
                    (before, after)
                }
            })
        }
    }
    .unwrap_or((inner, inner));
    (text.trim(), target.trim())
}

impl<'a> Reader<'a> {
    /// The link that `inner` is the inside of.
    pub(super) fn link(&mut self, inner: &'a str) -> Link<'a> {
        let at = self.at();
        // SugarCube can set variables as the link is picked.
        let (inner, change) = match (self.format, inner.split_once("][")) {
            (Format::SugarCube, Some((inner, change))) => (inner, Some(change)),
            _ => (inner, None),
        };
        let (text, target) = parts(self.format, inner);
        let change = change.map(|change| Item {
            at,
            last: at,
            kind: ItemKind::Logic(change),
        });
        Link {
            source: text,
            label: self.label(at, text),
            target: target.into(),
            actions: change.into_iter().collect(),
            needs: None,
        }
    }
}

pub(super) fn read<'a>(reader: &mut Reader<'a>, items: &mut Items<'a>) -> bool {
    let rest = reader.rest();
    let at = reader.at();
    if IMAGES.iter().any(|image| rest.starts_with(image))
        && let Some(end) = rest.find("]]")
    {
        reader.offset += end + "]]".len();
        items.push(
            at,
            ItemKind::Unsupported(Advice::with(NOT_TEXT, MigrationRemedy::Media)),
        );
        return true;
    }
    // A link is all on one line.
    let line = rest.split('\n').next().unwrap_or_default();
    let Some((inner, _)) = line
        .strip_prefix("[[")
        .and_then(|line| line.split_once("]]"))
    else {
        return false;
    };
    if inner.trim().is_empty() {
        return false;
    }
    let link = reader.link(inner);
    items.push(at, ItemKind::Link(link));
    reader.offset += inner.len() + "[[]]".len();
    true
}
