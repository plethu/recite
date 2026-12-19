//! Placed bands drawn with krilla, each span of text tagged into the document's structure.

use std::collections::BTreeMap;
use std::ops::Range;

use krilla::Data;
use krilla::annotation::{Annotation, LinkAnnotation, Target};
use krilla::destination::{Destination, XyzDestination};
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::num::NormalizedF32;
use krilla::paint::Fill;
use krilla::surface::Surface;
use krilla::tagging::{Artifact, ArtifactType, ContentTag, Identifier, SpanTag};
use krilla::text::{Font, GlyphId, KrillaGlyph, Tag};
use parley::Run;

use super::compose::indent;
use super::flow::{Mark, Text};
use super::pages::{MARGIN_TOP, MARGIN_X, MEASURE, Placed};
use super::typeset::{Ink, Paragraph};

const RULE_WIDTH: f32 = 1.2;
const HAIRLINE_WIDTH: f32 = 0.6;

/// Where drawn text goes in the structure tree.
pub(super) enum Tagging<'a> {
    /// Into the content slots of a text's spans, starting at the first.
    Slots {
        first: usize,
        slots: &'a mut [Vec<Identifier>],
    },
    /// Out of it, as page furniture such as a footer.
    Artifact(ArtifactType),
}

/// A link to draw once the page's content is finished.
pub(super) struct PendingLink {
    pub(super) rect: Rect,
    pub(super) link: usize,
    pub(super) block: String,
}

/// The fonts each laid-out run uses, embedded once.
#[derive(Default)]
pub(super) struct Fonts {
    embedded: BTreeMap<FontKey, Font>,
}

/// A font file, the face within it, and the variation axes set on it, by bits.
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct FontKey {
    blob: u64,
    index: u32,
    variations: Vec<(Tag, u32)>,
}

impl Fonts {
    fn for_run(&mut self, run: &Run<'_, Ink>) -> Option<Font> {
        let data = &run.font().data;
        let index = run.font().index;
        let variations: Vec<(Tag, f32)> = run
            .synthesis()
            .variation_settings()
            .map(|(tag, value)| (Tag::new(&tag.to_bytes()), value))
            .collect();
        let key = FontKey {
            blob: data.id(),
            index,
            variations: variations
                .iter()
                .map(|(tag, value)| (*tag, value.to_bits()))
                .collect(),
        };
        if let Some(font) = self.embedded.get(&key) {
            return Some(font.clone());
        }
        let (bytes, _) = data.clone().into_raw_parts();
        let font = Font::new_variable(Data::from(bytes), index, &variations)?;
        self.embedded.insert(key, font.clone());
        Some(font)
    }
}

/// Draws a page's bands and returns the links on it.
pub(super) fn bands(
    surface: &mut Surface<'_>,
    placed: &[Placed<'_>],
    texts: &[Text],
    slots: &mut [Vec<Identifier>],
    fonts: &mut Fonts,
) -> Result<Vec<PendingLink>, String> {
    let mut links = Vec::new();
    let mut previous: Option<&Placed<'_>> = None;
    for current in placed {
        let top = MARGIN_TOP + current.y;
        let bottom = top + current.band.height;
        let mut start = top;
        if let Some(resume) = current.resume {
            start -= resume.height;
            let origin = Point::from_xy(MARGIN_X + resume.x, start);
            let tagging = Tagging::Artifact(ArtifactType::PaginationOther);
            line_of(
                surface,
                &texts[resume.text].paragraph,
                0,
                origin,
                tagging,
                fonts,
            )?;
        }
        for level in 1..=current.band.depth {
            let continues = previous.is_some_and(|previous| previous.band.depth >= level);
            let from = match previous {
                Some(previous) if continues => MARGIN_TOP + previous.y + previous.band.height,
                _ => start,
            };
            let x = MARGIN_X + indent(level - 1) + 2.0;
            rectangle(surface, x, from, RULE_WIDTH, bottom - from, Ink::Teal);
        }
        for mark in &current.band.marks {
            match mark {
                // A section's rule only separates it from what comes before on the page.
                Mark::Hairline if previous.is_none() => {}
                Mark::Hairline => {
                    rectangle(
                        surface,
                        MARGIN_X,
                        top,
                        MEASURE,
                        HAIRLINE_WIDTH,
                        Ink::Hairline,
                    );
                }
                Mark::Line { text, line, x, y } => {
                    let text = &texts[*text];
                    let origin = Point::from_xy(MARGIN_X + x, top + y);
                    let tagging = Tagging::Slots {
                        first: text.first_slot,
                        slots: &mut *slots,
                    };
                    let drawn = line_of(surface, &text.paragraph, *line, origin, tagging, fonts)?;
                    for link in &text.links {
                        let rects = drawn
                            .spans
                            .iter()
                            .filter(|(span, ..)| *span == link.span)
                            .filter_map(|(_, left, right)| {
                                Rect::from_ltrb(*left, origin.y, *right, origin.y + drawn.height)
                            });
                        links.extend(rects.map(|rect| PendingLink {
                            rect,
                            link: link.index,
                            block: link.block.clone(),
                        }));
                    }
                }
            }
        }
        previous = Some(current);
    }
    Ok(links)
}

/// What a drawn line covers: its line box's height, and how far across each span reaches.
#[derive(Default)]
pub(super) struct DrawnLine {
    pub(super) height: f32,
    pub(super) spans: Vec<(usize, f32, f32)>,
}

/// Draws one line of a paragraph with its line box's top-left corner at `origin`.
pub(super) fn line_of(
    surface: &mut Surface<'_>,
    paragraph: &Paragraph,
    line: usize,
    origin: Point,
    mut tagging: Tagging<'_>,
    fonts: &mut Fonts,
) -> Result<DrawnLine, String> {
    let Some(line) = paragraph.layout.lines().nth(line) else {
        return Ok(DrawnLine::default());
    };
    let metrics = line.metrics();
    let baseline = origin.y + metrics.baseline - metrics.block_min_coord;
    let mut x = origin.x + metrics.inline_min_coord + metrics.offset;
    let mut drawn = DrawnLine {
        height: metrics.line_height,
        spans: Vec::new(),
    };
    for run in line.runs() {
        let font = fonts
            .for_run(&run)
            .ok_or_else(|| "a font the text needs can't be embedded".to_owned())?;
        let size = run.font_size();
        let mut stretch = Stretch::default();
        let mut joined = None;
        for cluster in run.visual_clusters() {
            let span = paragraph.span_at(cluster.text_range().start);
            if stretch.span != Some(span) {
                drawn
                    .spans
                    .extend(stretch.draw(surface, paragraph, baseline, &mut tagging, x));
                stretch = Stretch {
                    span: Some(span),
                    font: Some(font.clone()),
                    size,
                    x,
                    ink: cluster.style().brush,
                    glyphs: Vec::new(),
                };
            }
            // A ligature's glyph carries the text of every cluster it joins. Right to left, the
            // clusters it continues come before it.
            if cluster.is_ligature_continuation() {
                let range = cluster.text_range();
                match (run.is_rtl(), stretch.glyphs.last_mut()) {
                    (false, Some(glyph)) => glyph.text_range = cover(&glyph.text_range, &range),
                    _ => {
                        joined =
                            Some(joined.map_or(range.clone(), |joined| cover(&joined, &range)));
                    }
                }
                continue;
            }
            let range = match joined.take() {
                Some(joined) => cover(&joined, &cluster.text_range()),
                None => cluster.text_range(),
            };
            for glyph in cluster.glyphs() {
                stretch.glyphs.push(KrillaGlyph::new(
                    GlyphId::new(glyph.id),
                    glyph.advance / size,
                    glyph.x / size,
                    // parley measures offsets downwards; krilla, like fonts, upwards.
                    -glyph.y / size,
                    0.0,
                    range.clone(),
                    None,
                ));
                x += glyph.advance;
            }
        }
        drawn
            .spans
            .extend(stretch.draw(surface, paragraph, baseline, &mut tagging, x));
    }
    Ok(drawn)
}

/// The text two byte ranges cover between them.
fn cover(first: &Range<usize>, second: &Range<usize>) -> Range<usize> {
    first.start.min(second.start)..first.end.max(second.end)
}

/// Glyphs of one span drawn together, so each span is its own piece of tagged content.
#[derive(Default)]
struct Stretch {
    span: Option<usize>,
    font: Option<Font>,
    size: f32,
    x: f32,
    ink: Ink,
    glyphs: Vec<KrillaGlyph>,
}

impl Stretch {
    /// Draws the stretch, which ends at `end`, and returns its span and how far across it reaches.
    fn draw(
        &self,
        surface: &mut Surface<'_>,
        paragraph: &Paragraph,
        baseline: f32,
        tagging: &mut Tagging<'_>,
        end: f32,
    ) -> Option<(usize, f32, f32)> {
        let (span, font) = (self.span?, self.font.as_ref()?);
        if self.glyphs.is_empty() {
            return None;
        }
        let tag = match tagging {
            Tagging::Slots { .. } => ContentTag::Span(
                SpanTag::empty()
                    .with_lang(paragraph.languages.get(span).and_then(Option::as_deref)),
            ),
            Tagging::Artifact(kind) => ContentTag::Artifact(Artifact::new(*kind, None)),
        };
        let identifier = surface.start_tagged(tag);
        fill(surface, self.ink);
        surface.draw_glyphs(
            Point::from_xy(self.x, baseline),
            &self.glyphs,
            font.clone(),
            &paragraph.text,
            self.size,
            false,
        );
        surface.end_tagged();
        if let Tagging::Slots { first, slots } = tagging
            && let Some(slot) = slots.get_mut(*first + span)
        {
            slot.push(identifier);
        }
        Some((span, self.x, end))
    }
}

pub(super) fn link_annotation(link: &PendingLink, destination: XyzDestination) -> Annotation {
    Annotation::new_link(
        LinkAnnotation::new(
            link.rect,
            Target::Destination(Destination::Xyz(destination)),
        ),
        Some(link.block.clone()),
    )
}

fn rectangle(surface: &mut Surface<'_>, x: f32, y: f32, width: f32, height: f32, ink: Ink) {
    let Some(rect) = Rect::from_xywh(x, y, width, height) else {
        return;
    };
    let mut path = PathBuilder::new();
    path.push_rect(rect);
    let Some(path) = path.finish() else {
        return;
    };
    surface.start_tagged(ContentTag::Artifact(Artifact::new(
        ArtifactType::Layout,
        None,
    )));
    fill(surface, ink);
    surface.draw_path(&path);
    surface.end_tagged();
}

fn fill(surface: &mut Surface<'_>, ink: Ink) {
    surface.set_fill(Some(Fill {
        paint: ink.rgb().into(),
        opacity: NormalizedF32::ONE,
        rule: Default::default(),
    }));
}
