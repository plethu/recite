//! What a line that's left to convert says.
use super::format::Format;
use super::passage::Body;
use super::reader::{Reader, Until};
use super::sentence::pieces;
use super::syntax::{Item, ItemKind, visit};
use super::words::Words;
use crate::script::Spoken;
use crate::script::syntax::SourceLine;
use crate::script::text::Tags;
use crate::script::wording::{Wording, Words as _};

pub(super) fn spoken<'a>(left: &[SourceLine<'a>]) -> Vec<Spoken<'a>> {
    let format = Format::guess(left.iter().map(|line| line.text));
    let mut spoken = Vec::new();
    for at in left {
        let mut reader = Reader::new(format, Body::within(*at, at.text));
        let items = reader.items(Until::End);
        spoken.extend(said(*at, at.text.trim(), &items, true));
        visit(&items, &mut |item| {
            if let ItemKind::Link(link) = &item.kind {
                spoken.extend(said(*at, link.source, &link.label, false));
            }
        });
    }
    spoken
}

fn said<'a>(
    at: SourceLine<'a>,
    original: &'a str,
    items: &[Item<'a>],
    has_speaker: bool,
) -> Option<Spoken<'a>> {
    let words = Words {
        scope: None,
        tags: &Tags::default(),
        has_speaker,
    };
    let text = match pieces(items).and_then(|pieces| words.wording(pieces)) {
        Ok(Wording::Nothing) => return None,
        Ok(Wording::Always(text)) => Some(text),
        Ok(Wording::Either { .. }) | Err(_) => None,
    };
    Some(Spoken {
        at,
        id: None,
        original,
        text,
    })
}
