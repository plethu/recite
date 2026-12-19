//! The bands each kind of row is set as, and the structure it adds.

use std::num::NonZeroU16;

use krilla::tagging::Tag;

use super::super::super::rows::{Document, Target, Voice};
use super::super::flow::{Band, Item, Mark};
use super::super::typeset::Face;
use super::{Composer, group, indent, keep_together};

const BLOCK_GAP: f32 = 24.0;
const HEADING_GAP: f32 = 10.0;
const NUMBER_WIDTH: f32 = 18.0;
const TITLE_LEVEL: NonZeroU16 = NonZeroU16::MIN;
const SECTION_LEVEL: NonZeroU16 = NonZeroU16::MIN.saturating_add(1);

impl Composer<'_> {
    /// A row's words, with a note after them when they stand in for a missing translation.
    fn words(
        &mut self,
        face: Face,
        words: &str,
        untranslated: Option<&str>,
        measure: f32,
    ) -> usize {
        let Some(untranslated) = untranslated else {
            return self.text(&[(face, words)], Some(measure));
        };
        let note = format!(" ({untranslated})");
        let paragraph = self
            .setter
            .set_untranslated(&[(face, words), (Face::Note, &note)], Some(measure));
        self.add(paragraph)
    }

    pub(super) fn title(&mut self, document: &Document) {
        let title = self.text(&[(Face::Title, &document.title)], Some(self.width));
        let mut bands = self.line_bands(title, 0.0, 0);
        let mut nodes = vec![group(
            Tag::Hn(TITLE_LEVEL, Some(document.title.clone())),
            self.contents(title),
        )];
        if let Some(language) = &document.language {
            let line = self.text(&[(Face::Language, language)], Some(self.width));
            bands.extend(self.line_bands(line, 0.0, 0));
            nodes.push(group(Tag::P, self.contents(line)));
        }
        self.push_bands(bands);
        self.flow.structure.extend(nodes);
    }

    pub(super) fn block(&mut self, id: &str, location: &str) {
        self.close_section();
        self.flow.items.push(Item::Gap(BLOCK_GAP));
        let heading = self.text(&[(Face::Heading, id)], Some(self.width));
        let place = self.text(&[(Face::Location, location)], Some(self.width));
        let mut bands = vec![Band {
            height: HEADING_GAP,
            depth: 0,
            keep_with_next: true,
            anchor: Some(id.to_owned()),
            resume: None,
            marks: vec![Mark::Hairline],
        }];
        bands.extend(self.line_bands(heading, 0.0, 0));
        bands.extend(self.line_bands(place, 0.0, 0));
        for band in &mut bands {
            band.keep_with_next = true;
        }
        self.push_bands(bands);
        self.flow.items.push(Item::Gap(HEADING_GAP));
        self.section = Some(vec![
            group(
                Tag::Hn(SECTION_LEVEL, Some(id.to_owned())),
                self.contents(heading),
            ),
            group(Tag::P, self.contents(place)),
        ]);
    }

    pub(super) fn line(
        &mut self,
        depth: usize,
        voice: &Voice,
        direction: Option<&str>,
        words: &str,
        untranslated: Option<&str>,
        id: &str,
    ) -> Vec<Band> {
        let x = indent(depth);
        let id_text = self.id_text(id);
        let (id_x, measure) = self.id_place(id_text, x);
        let speaker = match voice {
            Voice::Speaker(name) => Some(name.to_uppercase()),
            Voice::Continuing(_) | Voice::Unspoken => None,
        };
        let direction = direction.map(|direction| match speaker {
            Some(_) => format!(" ({direction})"),
            None => format!("({direction})"),
        });
        let mut label = Vec::new();
        if let Some(speaker) = &speaker {
            label.push((Face::Speaker, speaker.as_str()));
        }
        if let Some(direction) = &direction {
            label.push((Face::Direction, direction.as_str()));
        }
        let face = match voice {
            Voice::Unspoken => Face::Unspoken,
            Voice::Speaker(_) | Voice::Continuing(_) => Face::Body,
        };
        let body = self.words(face, words, untranslated, measure);
        let mut bands = Vec::new();
        let mut nodes = Vec::new();
        if !label.is_empty() {
            let label = self.text(&label, Some(self.width - x));
            let mut label_bands = self.line_bands(label, x, depth);
            for band in &mut label_bands {
                band.keep_with_next = true;
            }
            bands.extend(label_bands);
            nodes.push(group(Tag::P, self.contents(label)));
        }
        let mut body_bands = self.line_bands(body, x, depth);
        self.beside_first_line(&mut body_bands, body, id_text, id_x);
        keep_together(&mut body_bands);
        let name = match voice {
            Voice::Speaker(name) | Voice::Continuing(name) => Some(name),
            Voice::Unspoken => None,
        };
        if let Some(name) = name {
            let resume = self.resume(name, x);
            for band in &mut body_bands {
                band.resume = Some(resume);
            }
        }
        bands.extend(body_bands);
        let mut body_nodes = self.contents(body);
        body_nodes.extend(self.contents(id_text));
        nodes.push(group(Tag::P, body_nodes));
        self.push_node(group(Tag::Div, nodes));
        bands
    }

    pub(super) fn cue(&mut self, depth: usize, text: &str) -> Vec<Band> {
        let cue = self.text(&[(Face::Cue, text)], Some(self.width - indent(depth)));
        let mut bands = self.line_bands(cue, indent(depth), depth);
        keep_together(&mut bands);
        let node = group(Tag::P, self.contents(cue));
        self.push_node(node);
        bands
    }

    pub(super) fn jump(&mut self, depth: usize, target: &Target) -> Vec<Band> {
        let arrow = format!("→ {}", target.label());
        let jump = self.text(
            &[(target_face(target), &arrow)],
            Some(self.width - indent(depth)),
        );
        let link = self.link(jump, 0, target);
        let mut bands = self.line_bands(jump, indent(depth), depth);
        keep_together(&mut bands);
        let node = group(Tag::P, self.linked_contents(jump, 0, link));
        self.push_node(node);
        bands
    }

    pub(super) fn choice(
        &mut self,
        depth: usize,
        number: usize,
        (words, untranslated): (&str, Option<&str>),
        requires: Option<&str>,
        target: &Target,
        id: &str,
    ) -> Vec<Band> {
        let x = indent(depth);
        let text_x = x + NUMBER_WIDTH;
        let id_text = self.id_text(id);
        let (id_x, measure) = self.id_place(id_text, text_x);
        let number_text = self.text(&[(Face::Number, &format!("{number}."))], None);
        let body = self.words(Face::Body, words, untranslated, measure);
        let requires = requires.map(|requires| format!("{requires}  "));
        let arrow = format!("→ {}", target.label());
        let mut meta_spans = Vec::new();
        if let Some(requires) = &requires {
            meta_spans.push((Face::Note, requires.as_str()));
        }
        meta_spans.push((target_face(target), arrow.as_str()));
        let meta = self.text(&meta_spans, Some(measure));
        let target_span = meta_spans.len() - 1;
        let link = self.link(meta, target_span, target);
        let mut bands = self.line_bands(body, text_x, depth);
        self.beside_first_line(&mut bands, body, number_text, x);
        self.beside_first_line(&mut bands, body, id_text, id_x);
        bands.extend(self.line_bands(meta, text_x, depth));
        keep_together(&mut bands);
        let mut body_nodes = self.contents(body);
        body_nodes.extend(self.contents(id_text));
        let meta_nodes = self.linked_contents(meta, target_span, link);
        self.list.push(group(
            Tag::LI,
            vec![
                group(Tag::Lbl, self.contents(number_text)),
                group(
                    Tag::LBody,
                    vec![group(Tag::P, body_nodes), group(Tag::P, meta_nodes)],
                ),
            ],
        ));
        bands
    }
}

fn target_face(target: &Target) -> Face {
    match target {
        Target::Block(_) | Target::Omitted(_) => Face::Target,
        Target::End(_) => Face::End,
    }
}
