//! A composed script: its paragraphs, the bands they're cut into to stack down the page, and the
//! tagged structure that points into them.

use krilla::tagging::TagKind;

use super::typeset::Paragraph;

pub(super) struct Flow {
    pub(super) texts: Vec<Text>,
    pub(super) items: Vec<Item>,
    pub(super) structure: Vec<Node>,
    pub(super) slots: usize,
    pub(super) links: usize,
}

/// A paragraph, the first content slot its spans are tagged into, and the spans that link to a
/// block.
pub(super) struct Text {
    pub(super) paragraph: Paragraph,
    pub(super) first_slot: usize,
    pub(super) links: Vec<Link>,
}

pub(super) struct Link {
    pub(super) span: usize,
    pub(super) index: usize,
    pub(super) block: String,
}

pub(super) enum Item {
    /// Space between rows, dropped at the top of a page.
    Gap(f32),
    Band(Band),
}

/// A strip of the page that stays whole: one line of text, with anything beside it.
pub(super) struct Band {
    pub(super) height: f32,
    /// How many branches the band sits inside, each drawn as a rule down its left edge.
    pub(super) depth: usize,
    /// Kept on the same page as the band after it.
    pub(super) keep_with_next: bool,
    /// The block whose heading starts here.
    pub(super) anchor: Option<String>,
    /// Drawn above the band when it starts a page.
    pub(super) resume: Option<Resume>,
    pub(super) marks: Vec<Mark>,
}

/// A one-line label that picks up where a page break cut in, such as the speaker of a speech.
/// It is page furniture, outside the tagged structure.
#[derive(Clone, Copy)]
pub(super) struct Resume {
    pub(super) text: usize,
    pub(super) x: f32,
    pub(super) height: f32,
}

pub(super) enum Mark {
    /// One line of a text, its line box's top `y` below the band's top.
    Line {
        text: usize,
        line: usize,
        x: f32,
        y: f32,
    },
    /// A rule across the page.
    Hairline,
}

/// The tagged structure, with content slots the drawing fills with what it marks.
pub(super) enum Node {
    Group(TagKind, Vec<Node>),
    Content(usize),
    Link { slot: usize, link: usize },
}
