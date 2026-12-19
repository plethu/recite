//! Text set with parley in the faces Recite embeds. Scripts those faces lack fall back to the
//! system's fonts.

use std::ops::Range;
use std::sync::Arc;

use krilla::color::rgb;

use super::super::rows::Languages;
use parley::fontique::Blob;
use parley::{FontContext, FontFamily, FontStyle, FontWeight, Language, Layout, LayoutContext};
use parley::{LineHeight, StyleProperty};

/// The colours of Writer's print palette, as sRGB.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Ink {
    #[default]
    Text,
    Muted,
    Plum,
    Teal,
    Hairline,
}

impl Ink {
    pub(super) fn rgb(self) -> rgb::Color {
        match self {
            Self::Text => rgb::Color::new(48, 36, 49),
            Self::Muted => rgb::Color::new(83, 69, 81),
            Self::Plum => rgb::Color::new(104, 62, 98),
            Self::Teal => rgb::Color::new(15, 107, 111),
            Self::Hairline => rgb::Color::new(222, 217, 212),
        }
    }
}

/// The type styles a script is set in.
#[derive(Clone, Copy, Debug)]
pub(super) enum Face {
    Title,
    Language,
    Heading,
    Location,
    Body,
    Unspoken,
    Speaker,
    Direction,
    Cue,
    Note,
    Id,
    Number,
    Target,
    /// Where a row ends the conversation, set apart from a block it leads to.
    End,
    Footer,
}

/// Which of a script's languages a face's text is in.
enum Tongue {
    /// The script's own words, or the source's where a translation lacks them.
    Words,
    /// Recite's cues, notes and labels.
    Interface,
    /// Identifiers and numbers, which take the document's language.
    Neutral,
}

struct Style {
    family: &'static str,
    size: f32,
    weight: f32,
    italic: bool,
    ink: Ink,
    letter_spacing: f32,
}

impl Style {
    fn properties(&self) -> [StyleProperty<'static, Ink>; 6] {
        [
            StyleProperty::FontFamily(FontFamily::Source(self.family.into())),
            StyleProperty::FontSize(self.size),
            StyleProperty::FontWeight(FontWeight::new(self.weight)),
            StyleProperty::FontStyle(if self.italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            }),
            StyleProperty::Brush(self.ink),
            StyleProperty::LetterSpacing(self.letter_spacing),
        ]
    }
}

/// The faces the styles below draw in; the rest of Writer's inventory stays out of the binary.
const FACES: [recite_fonts::Face; 8] = [
    recite_fonts::FRAUNCES_DISPLAY,
    recite_fonts::LITERATA,
    recite_fonts::LITERATA_ITALIC,
    recite_fonts::IBM_PLEX_SANS,
    recite_fonts::IBM_PLEX_SANS_ITALIC,
    recite_fonts::IBM_PLEX_SANS_SEMIBOLD,
    recite_fonts::IBM_PLEX_MONO,
    recite_fonts::IBM_PLEX_MONO_MEDIUM,
];

const PROSE: &str = "Literata, serif";
const SANS: &str = "IBM Plex Sans, sans-serif";
const MONO: &str = "IBM Plex Mono, monospace";
const LINE_HEIGHT: f32 = 1.45;

impl Face {
    fn style(self) -> Style {
        let style = |family, size, weight, italic, ink| Style {
            family,
            size,
            weight,
            italic,
            ink,
            letter_spacing: 0.0,
        };
        match self {
            Self::Title => style(
                "Fraunces 72pt Soft, Literata, serif",
                24.0,
                600.0,
                false,
                Ink::Plum,
            ),
            Self::Language => style(SANS, 10.0, 400.0, false, Ink::Muted),
            Self::Heading => style(MONO, 13.0, 500.0, false, Ink::Plum),
            Self::Location => style(MONO, 8.5, 400.0, false, Ink::Muted),
            // Sized to read aloud from a stand at arm's length.
            Self::Body => style(PROSE, 12.0, 400.0, false, Ink::Text),
            Self::Unspoken => style(PROSE, 12.0, 400.0, true, Ink::Text),
            Self::Speaker => Style {
                letter_spacing: 0.7,
                ..style(SANS, 9.5, 600.0, false, Ink::Plum)
            },
            Self::Direction => style(SANS, 10.0, 400.0, true, Ink::Muted),
            Self::Cue => style(SANS, 10.0, 400.0, true, Ink::Teal),
            Self::Note => style(SANS, 9.5, 400.0, true, Ink::Muted),
            Self::Id => style(MONO, 8.5, 400.0, false, Ink::Muted),
            Self::Number => style(SANS, 11.0, 600.0, false, Ink::Plum),
            Self::Target => style(MONO, 9.0, 400.0, false, Ink::Teal),
            Self::End => style(MONO, 9.0, 400.0, false, Ink::Muted),
            Self::Footer => style(SANS, 8.0, 400.0, false, Ink::Muted),
        }
    }

    fn tongue(self) -> Tongue {
        match self {
            Self::Title | Self::Body | Self::Unspoken | Self::Speaker | Self::Direction => {
                Tongue::Words
            }
            Self::Language | Self::Cue | Self::Note | Self::End | Self::Footer => Tongue::Interface,
            Self::Heading | Self::Location | Self::Id | Self::Number | Self::Target => {
                Tongue::Neutral
            }
        }
    }
}

/// Laid-out text, with the byte range of each span it was built from and the language each span
/// declares where it differs from the document's. An empty tag declares it unknown.
pub(super) struct Paragraph {
    pub(super) text: String,
    pub(super) layout: Layout<Ink>,
    pub(super) spans: Vec<Range<usize>>,
    pub(super) languages: Vec<Option<String>>,
}

impl Paragraph {
    /// The span a byte of the text belongs to.
    pub(super) fn span_at(&self, index: usize) -> usize {
        self.spans
            .iter()
            .position(|span| span.contains(&index))
            .unwrap_or(self.spans.len().saturating_sub(1))
    }
}

pub(super) struct Typesetter {
    fonts: FontContext,
    layouts: LayoutContext<Ink>,
    words: Tag,
    source: Tag,
    interface: Tag,
}

/// A language as the document declares it and as parley shapes and breaks text in it.
#[derive(Clone)]
struct Tag {
    name: Option<String>,
    language: Option<Language>,
}

impl Tag {
    fn new(name: Option<&str>) -> Self {
        Self {
            name: name.map(str::to_owned),
            language: name.and_then(|name| Language::parse(name).ok()),
        }
    }
}

impl Typesetter {
    pub(super) fn new(languages: &Languages) -> Self {
        let mut fonts = FontContext::new();
        for face in FACES {
            fonts
                .collection
                .register_fonts(Blob::new(Arc::new(face.data)), None);
        }
        Self {
            fonts,
            layouts: LayoutContext::new(),
            words: Tag::new(languages.words.as_deref()),
            source: Tag::new(languages.source.as_deref()),
            interface: Tag::new(Some(&languages.interface)),
        }
    }

    /// Sets spans of text as one paragraph, wrapped to `width` when given.
    pub(super) fn set(&mut self, spans: &[(Face, &str)], width: Option<f32>) -> Paragraph {
        let words = self.words.clone();
        self.set_in(spans, width, &words)
    }

    /// Sets a paragraph whose words keep the source's language, which a translation lacks.
    pub(super) fn set_untranslated(
        &mut self,
        spans: &[(Face, &str)],
        width: Option<f32>,
    ) -> Paragraph {
        let source = self.source.clone();
        self.set_in(spans, width, &source)
    }

    fn set_in(&mut self, spans: &[(Face, &str)], width: Option<f32>, words: &Tag) -> Paragraph {
        let mut text = String::new();
        let mut ranges = Vec::with_capacity(spans.len());
        for (_, span) in spans {
            let start = text.len();
            text.push_str(span);
            ranges.push(start..text.len());
        }
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, &text, 1.0, false);
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            LINE_HEIGHT,
        )));
        let tags = spans
            .iter()
            .map(|(face, _)| match face.tongue() {
                Tongue::Words => words,
                Tongue::Interface => &self.interface,
                Tongue::Neutral => &self.words,
            })
            .collect::<Vec<_>>();
        // The first span's style is the paragraph's own, which sets the height of its lines.
        if let (Some((face, _)), Some(tag)) = (spans.first(), tags.first()) {
            builder.push_default(StyleProperty::Locale(tag.language));
            for property in face.style().properties() {
                builder.push_default(property);
            }
        }
        for (((face, _), range), tag) in spans.iter().zip(&ranges).zip(&tags).skip(1) {
            builder.push(StyleProperty::Locale(tag.language), range.clone());
            for property in face.style().properties() {
                builder.push(property, range.clone());
            }
        }
        let languages = tags
            .iter()
            .map(|tag| (tag.name != self.words.name).then(|| tag.name.clone().unwrap_or_default()))
            .collect();
        let mut layout = builder.build(&text);
        layout.break_all_lines(width);
        Paragraph {
            text,
            layout,
            spans: ranges,
            languages,
        }
    }
}
