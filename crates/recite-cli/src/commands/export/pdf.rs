//! The script as a tagged A4 PDF, set in the faces Recite embeds.

mod compose;
mod draw;
mod flow;
mod pages;
mod typeset;

use std::collections::BTreeMap;
use std::mem;

use krilla::configure::{Accessibility, ConfigurationBuilder};
use krilla::destination::XyzDestination;
use krilla::geom::Point;
use krilla::metadata::Metadata;
use krilla::outline::{Outline, OutlineNode};
use krilla::tagging::{ArtifactType, Identifier, Node as TagNode, Tag, TagGroup, TagTree};
use krilla::{Document as Pdf, SerializeSettings};

use super::rows::Document;
use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use draw::{Fonts, Tagging};
use flow::{Flow, Node};
use pages::{MARGIN_TOP, MARGIN_X, MEASURE, PAGE_HEIGHT};
use typeset::{Face, Typesetter};

/// How far below the page's top the running head's line box starts.
const HEAD_TOP: f32 = MARGIN_TOP - 30.0;
/// How far below the page's top the footer's line box starts.
const FOOTER_TOP: f32 = PAGE_HEIGHT - 44.0;

pub(super) fn render(document: &Document, messages: &Messages) -> Result<Vec<u8>, CliError> {
    let language = document.languages.words.as_deref();
    let mut setter = Typesetter::new(&document.languages);
    let flow = compose::compose(document, &mut setter, messages, MEASURE);
    let pages = pages::paginate(&flow.items);
    // Printed pages of each language look alike, so the footer names the language too.
    let footer = match language {
        Some(language) => format!("{} · {language}", document.title),
        None => document.title.clone(),
    };
    let footer_title = setter.set(&[(Face::Footer, &footer)], None);

    let mut anchors = BTreeMap::new();
    let mut outline = Outline::new();
    for (index, placed) in pages.iter().enumerate() {
        for placed in placed {
            if let Some(block) = &placed.band.anchor {
                let destination =
                    XyzDestination::new(index, Point::from_xy(MARGIN_X, MARGIN_TOP + placed.y));
                outline.push_child(OutlineNode::new(block.clone(), destination.clone()));
                anchors.insert(block.as_str(), destination);
            }
        }
    }

    let mut pdf = Pdf::new_with(settings(document.languages_known())?);
    let mut slots = vec![Vec::new(); flow.slots];
    let mut links = vec![Vec::new(); flow.links];
    let mut fonts = Fonts::default();
    let count = pages.len();
    let mut open_block = None;
    for (index, placed) in pages.iter().enumerate() {
        let mut page = pdf.start_page();
        let mut surface = page.surface();
        let pending = draw::bands(&mut surface, placed, &flow.texts, &mut slots, &mut fonts)
            .map_err(pdf_error)?;
        let number = setter.set(&[(Face::Footer, &format!("{} / {count}", index + 1))], None);
        let mut furniture = vec![
            (&footer_title, MARGIN_X, FOOTER_TOP, ArtifactType::Footer),
            (
                &number,
                MARGIN_X + MEASURE - number.layout.width(),
                FOOTER_TOP,
                ArtifactType::PageNumber,
            ),
        ];
        // A page that opens partway through a block names it at the top.
        let opens_block = placed
            .first()
            .is_some_and(|placed| placed.band.anchor.is_some());
        let head = open_block.filter(|_| !opens_block).map(|block: &str| {
            let label = messages.format(MsgId::CliScriptContinued, [("name", block.to_owned())]);
            setter.set(&[(Face::Location, &label)], None)
        });
        if let Some(head) = &head {
            furniture.push((head, MARGIN_X, HEAD_TOP, ArtifactType::Header));
        }
        if let Some(block) = placed
            .iter()
            .rev()
            .find_map(|placed| placed.band.anchor.as_deref())
        {
            open_block = Some(block);
        }
        for (paragraph, x, y, kind) in furniture {
            let origin = Point::from_xy(x, y);
            draw::line_of(
                &mut surface,
                paragraph,
                0,
                origin,
                Tagging::Artifact(kind),
                &mut fonts,
            )
            .map_err(pdf_error)?;
        }
        surface.finish();
        for link in pending {
            if let Some(destination) = anchors.get(link.block.as_str()) {
                let annotation = draw::link_annotation(&link, destination.clone());
                links[link.link].push(page.add_tagged_annotation(annotation));
            }
        }
        page.finish();
    }

    let mut tree = TagTree::new().with_lang(language.map(str::to_owned));
    for node in tag_nodes(flow, &mut slots, &mut links) {
        tree.push(node);
    }
    pdf.set_tag_tree(tree);
    pdf.set_outline(outline);
    let mut metadata = Metadata::new().title(document.title.clone());
    if let Some(language) = language {
        metadata = metadata.language(language.to_owned());
    }
    pdf.set_metadata(metadata);
    pdf.finish().map_err(|error| pdf_error(error.to_string()))
}

/// Tagged, so a screen reader reads the script in order with its headings and lists. PDF/UA also
/// needs every text's language, which a project names for its source only in `[prose]`, so a
/// script claims it only when each language is known.
fn settings(languages_known: bool) -> Result<SerializeSettings, CliError> {
    let mut configuration = ConfigurationBuilder::new();
    if languages_known {
        configuration = configuration.with_accessibility_validator(Accessibility::UA1);
    }
    let configuration = configuration
        .finish()
        .map_err(|error| pdf_error(format!("{error:?}")))?;
    Ok(SerializeSettings {
        configuration,
        ..SerializeSettings::default()
    })
}

fn tag_nodes(
    flow: Flow,
    slots: &mut [Vec<Identifier>],
    links: &mut [Vec<Identifier>],
) -> Vec<TagNode> {
    flow.structure
        .into_iter()
        .flat_map(|node| tag_node(node, slots, links))
        .collect()
}

fn tag_node(
    node: Node,
    slots: &mut [Vec<Identifier>],
    links: &mut [Vec<Identifier>],
) -> Vec<TagNode> {
    match node {
        Node::Group(kind, children) => {
            let children = children
                .into_iter()
                .flat_map(|child| tag_node(child, slots, links))
                .collect::<Vec<_>>();
            vec![TagGroup::with_children(kind, children).into()]
        }
        Node::Content(slot) => content(slots, slot),
        Node::Link { slot, link } => {
            let annotations = links.get_mut(link).map(mem::take).unwrap_or_default();
            let text = content(slots, slot);
            if annotations.is_empty() {
                return text;
            }
            let children = text
                .into_iter()
                .chain(annotations.into_iter().map(Into::into))
                .collect();
            vec![TagGroup::with_children(Tag::Link, children).into()]
        }
    }
}

fn content(slots: &mut [Vec<Identifier>], slot: usize) -> Vec<TagNode> {
    slots
        .get_mut(slot)
        .map(mem::take)
        .unwrap_or_default()
        .into_iter()
        .map(Into::into)
        .collect()
}

fn pdf_error(reason: impl Into<String>) -> CliError {
    CliError::ExportPdf {
        reason: reason.into(),
    }
}
