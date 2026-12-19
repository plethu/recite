//! A script's rows set as bands to stack down the page, with the document structure that tags
//! them for screen readers.

use std::collections::BTreeMap;
use std::mem;

use krilla::tagging::{ListNumbering, Tag, TagKind};

use super::super::rows::{Document, ID_COLUMN_CHARS, Row, Target};
use super::flow::{Band, Flow, Item, Link, Mark, Node, Resume, Text};
use super::typeset::{Face, Paragraph, Typesetter};
use crate::i18n::{Messages, MsgId};

mod row_bands;

const ROW_GAP: f32 = 8.0;
const CHOICE_GAP: f32 = 4.0;
/// Between cues in a run, which read as one group of directions.
const CUE_GAP: f32 = 2.0;
/// How far each level of branching steps in.
const DEPTH_STEP: f32 = 16.0;
/// Space between a row's text and the ID column.
const GUTTER: f32 = 18.0;

pub(super) fn compose(
    document: &Document,
    setter: &mut Typesetter,
    messages: &Messages,
    width: f32,
) -> Flow {
    let mut composer = Composer {
        setter,
        messages,
        width,
        id_column: 0.0,
        flow: Flow {
            texts: Vec::new(),
            items: Vec::new(),
            structure: Vec::new(),
            slots: 0,
            links: 0,
        },
        section: None,
        list: Vec::new(),
        ids: BTreeMap::new(),
        resumes: BTreeMap::new(),
    };
    // IDs are set first, so every row's text can share one measure beside the widest.
    for row in &document.rows {
        if let Row::Line { id, .. } | Row::Choice { id, .. } = row {
            let text = composer.text(&[(Face::Id, id)], None);
            composer.id_column = composer.id_column.max(composer.width_of(text));
            composer.ids.insert(id.clone(), text);
        }
    }
    let limit = composer
        .setter
        .set(&[(Face::Id, &"0".repeat(ID_COLUMN_CHARS))], None)
        .layout
        .width();
    composer.id_column = composer.id_column.min(limit);
    composer.title(document);
    let mut previous = None;
    for (index, row) in document.rows.iter().enumerate() {
        composer.row(row, previous, document.rows.get(index + 1));
        previous = Some(row);
    }
    composer.close_section();
    composer.flow
}

struct Composer<'a> {
    setter: &'a mut Typesetter,
    messages: &'a Messages,
    width: f32,
    id_column: f32,
    flow: Flow,
    section: Option<Vec<Node>>,
    list: Vec<Node>,
    /// Each row's ID, set ahead and taken when its row is composed.
    ids: BTreeMap<String, usize>,
    /// The continued-speech label set for each speaker, by name.
    resumes: BTreeMap<String, usize>,
}

impl Composer<'_> {
    fn row(&mut self, row: &Row, previous: Option<&Row>, next: Option<&Row>) {
        if !row.continues_list() {
            self.close_list();
        }
        let gap = match (previous, row) {
            (Some(Row::Cue { .. }), Row::Cue { .. } | Row::Jump { .. }) => CUE_GAP,
            _ if row.continues_list() => CHOICE_GAP,
            _ => ROW_GAP,
        };
        let mut bands = match row {
            Row::Block { id, location } => return self.block(id, location),
            Row::Line {
                depth,
                voice,
                direction,
                text,
                untranslated,
                id,
            } => self.line(
                *depth,
                voice,
                direction.as_deref(),
                text,
                untranslated.as_deref(),
                id,
            ),
            Row::Cue { depth, text } => self.cue(*depth, text),
            Row::Jump { depth, target } => self.jump(*depth, target),
            Row::Choice {
                depth,
                number,
                text,
                untranslated,
                requires,
                target,
                id,
            } => self.choice(
                *depth,
                *number,
                (text, untranslated.as_deref()),
                requires.as_deref(),
                target,
                id,
            ),
        };
        if leads_on(row, previous, next)
            && let Some(last) = bands.last_mut()
        {
            last.keep_with_next = true;
        }
        self.flow.items.push(Item::Gap(gap));
        self.push_bands(bands);
    }

    fn id_text(&mut self, id: &str) -> usize {
        match self.ids.remove(id) {
            Some(text) => text,
            None => self.text(&[(Face::Id, id)], None),
        }
    }

    /// Where a row's ID sits, and the measure left for its text from `x`.
    fn id_place(&self, id_text: usize, x: f32) -> (f32, f32) {
        let id_x = self.width - self.width_of(id_text).max(self.id_column);
        (id_x, id_x - x - GUTTER)
    }

    /// The label that names a speaker again where a page break cuts into their speech.
    fn resume(&mut self, name: &str, x: f32) -> Resume {
        let text = match self.resumes.get(name) {
            Some(&text) => text,
            None => {
                let label = self
                    .messages
                    .format(MsgId::CliScriptContinued, [("name", name.to_uppercase())]);
                let text = self.text(&[(Face::Speaker, &label)], None);
                self.resumes.insert(name.to_owned(), text);
                text
            }
        };
        let height = self.flow.texts[text]
            .paragraph
            .layout
            .lines()
            .next()
            .map_or(0.0, |line| line.metrics().line_height);
        Resume { text, x, height }
    }

    fn text(&mut self, spans: &[(Face, &str)], width: Option<f32>) -> usize {
        let paragraph = self.setter.set(spans, width);
        self.add(paragraph)
    }

    fn add(&mut self, paragraph: Paragraph) -> usize {
        let first_slot = self.flow.slots;
        self.flow.slots += paragraph.spans.len();
        self.flow.texts.push(Text {
            paragraph,
            first_slot,
            links: Vec::new(),
        });
        self.flow.texts.len() - 1
    }

    fn width_of(&self, text: usize) -> f32 {
        self.flow.texts[text].paragraph.layout.width()
    }

    fn contents(&self, text: usize) -> Vec<Node> {
        let text = &self.flow.texts[text];
        (0..text.paragraph.spans.len())
            .map(|span| Node::Content(text.first_slot + span))
            .collect()
    }

    /// Links a span of a text to the block a target names. An end leads nowhere.
    fn link(&mut self, text: usize, span: usize, target: &Target) -> Option<usize> {
        let Target::Block(block) = target else {
            return None;
        };
        let index = self.flow.links;
        self.flow.links += 1;
        self.flow.texts[text].links.push(Link {
            span,
            index,
            block: block.clone(),
        });
        Some(index)
    }

    /// A text's content, with its linked span tagged as a link.
    fn linked_contents(&self, text: usize, span: usize, link: Option<usize>) -> Vec<Node> {
        let mut nodes = self.contents(text);
        if let (Some(link), Some(node)) = (link, nodes.get_mut(span)) {
            *node = Node::Link {
                slot: self.flow.texts[text].first_slot + span,
                link,
            };
        }
        nodes
    }

    /// One band for each line of a text.
    fn line_bands(&self, text: usize, x: f32, depth: usize) -> Vec<Band> {
        self.flow.texts[text]
            .paragraph
            .layout
            .lines()
            .enumerate()
            .map(|(line, metrics)| Band {
                height: metrics.metrics().line_height,
                depth,
                keep_with_next: false,
                anchor: None,
                resume: None,
                marks: vec![Mark::Line {
                    text,
                    line,
                    x,
                    y: 0.0,
                }],
            })
            .collect()
    }

    /// Puts a one-line text beside the first line of another, on the same baseline.
    fn beside_first_line(&self, bands: &mut [Band], text: usize, beside: usize, x: f32) {
        let Some(first) = bands.first_mut() else {
            return;
        };
        let y = baseline(&self.flow.texts[text].paragraph)
            - baseline(&self.flow.texts[beside].paragraph);
        first.marks.push(Mark::Line {
            text: beside,
            line: 0,
            x,
            y,
        });
    }

    fn push_bands(&mut self, bands: Vec<Band>) {
        self.flow.items.extend(bands.into_iter().map(Item::Band));
    }

    fn push_node(&mut self, node: Node) {
        match &mut self.section {
            Some(section) => section.push(node),
            None => self.flow.structure.push(node),
        }
    }

    fn close_list(&mut self) {
        if self.list.is_empty() {
            return;
        }
        let items = mem::take(&mut self.list);
        self.push_node(group(Tag::L(ListNumbering::Decimal), items));
    }

    fn close_section(&mut self) {
        self.close_list();
        if let Some(section) = self.section.take() {
            self.flow.structure.push(group(Tag::Section, section));
        }
    }
}

/// Whether a row stays on the page with the next: a block's heading starts a page with at least
/// two rows, a prompt and its choices stay together, a cue that opens a branch stays with the
/// branch's first row, and a jump stays with what it follows.
fn leads_on(row: &Row, previous: Option<&Row>, next: Option<&Row>) -> bool {
    match (row, next) {
        (_, None | Some(Row::Block { .. })) => false,
        (_, Some(Row::Jump { .. })) => true,
        (_, Some(next)) if next.continues_list() => true,
        _ if matches!(previous, Some(Row::Block { .. })) => true,
        (Row::Line { depth, .. }, Some(Row::Choice { depth: next, .. })) => depth == next,
        (Row::Cue { depth, .. }, Some(next)) => next.depth() > *depth,
        _ => false,
    }
}

fn group(kind: impl Into<TagKind>, children: Vec<Node>) -> Node {
    Node::Group(kind.into(), children)
}

/// How far rows inside `depth` branches step in.
pub(super) fn indent(depth: usize) -> f32 {
    f32::from(u16::try_from(depth).unwrap_or(u16::MAX)) * DEPTH_STEP
}

/// The first line's baseline, below the top of its line box.
fn baseline(paragraph: &Paragraph) -> f32 {
    paragraph.layout.lines().next().map_or(0.0, |line| {
        let metrics = line.metrics();
        metrics.baseline - metrics.block_min_coord
    })
}

/// Keeps a row's first two lines and last two lines together, so no page starts or ends with
/// one line of it.
fn keep_together(bands: &mut [Band]) {
    let count = bands.len();
    if count < 2 {
        return;
    }
    bands[0].keep_with_next = true;
    bands[count - 2].keep_with_next = true;
}
