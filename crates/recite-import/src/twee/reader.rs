//! Reads what a passage is made of. What each story format adds is in its own module.
use std::borrow::Cow;
use std::collections::BTreeSet;

use super::format::Format;
use super::html::ZERO_WIDTH_SPACE;
use super::passage::Body;
use super::scan::variable_len;
use super::syntax::{Item, ItemKind};
use super::{harlowe, html, link, sugarcube};
use crate::script::syntax::{MAX_NESTING, Problem, SourceLine};

/// What ends the part of a passage that's being read.
#[derive(Clone, Copy)]
pub(super) enum Until {
    End,
    /// The `]` of a Harlowe hook.
    Hook,
    /// The `}` of Harlowe text with no line breaks.
    Collapsed,
    /// One of these SugarCube macros.
    Macro(&'static [&'static str]),
}

pub(super) struct Reader<'a> {
    pub(super) format: Format,
    pub(super) body: Body<'a>,
    pub(super) offset: usize,
    /// Whether line breaks show as spaces.
    pub(super) joins_lines: bool,
    /// The styles that are on.
    pub(super) styles: Vec<&'static str>,
    /// How many parts of the passage this is inside.
    levels: usize,
    /// The SugarCube macros that nothing further on closes.
    pub(super) never_closed: BTreeSet<&'a str>,
    /// What leaves no way to tell where its parts start and end.
    pub(super) problems: Vec<Problem<'a>>,
    pub(super) losses: Vec<Problem<'a>>,
}

/// Items as they're read, with the text since the last one.
#[derive(Default)]
pub(super) struct Items<'a> {
    items: Vec<Item<'a>>,
    text: String,
    at: Option<SourceLine<'a>>,
}

impl<'a> Items<'a> {
    pub(super) fn text(&mut self, at: SourceLine<'a>, text: &str) {
        self.at.get_or_insert(at);
        self.text.push_str(text);
    }

    pub(super) fn push(&mut self, at: SourceLine<'a>, kind: ItemKind<'a>) {
        self.add(Item { at, last: at, kind });
    }

    pub(super) fn add(&mut self, item: Item<'a>) {
        self.end_text();
        self.items.push(item);
    }

    pub(super) fn append(&mut self, mut items: Vec<Item<'a>>) {
        self.end_text();
        self.items.append(&mut items);
    }

    fn end_text(&mut self) {
        if let Some(at) = self.at.take() {
            let kind = ItemKind::Text(std::mem::take(&mut self.text));
            self.items.push(Item { at, last: at, kind });
        }
    }

    fn finish(mut self) -> Vec<Item<'a>> {
        self.end_text();
        self.items
    }
}

impl<'a> Reader<'a> {
    pub(super) const fn new(format: Format, body: Body<'a>) -> Self {
        Self {
            format,
            body,
            offset: 0,
            joins_lines: false,
            styles: Vec::new(),
            levels: 0,
            never_closed: BTreeSet::new(),
            problems: Vec::new(),
            losses: Vec::new(),
        }
    }

    pub(super) fn rest(&self) -> &'a str {
        &self.body.text[self.offset..]
    }

    /// The line that's being read.
    pub(super) fn at(&self) -> SourceLine<'a> {
        self.body.line(self.offset)
    }

    /// The line that what was just read ends on.
    pub(super) fn last(&self) -> SourceLine<'a> {
        self.body.line(self.offset.saturating_sub(1))
    }

    /// Whether only spaces come before this on its line.
    pub(super) fn is_line_start(&self) -> bool {
        let before = &self.body.text[..self.offset];
        let line = before.rfind('\n').map_or(before, |end| &before[end + 1..]);
        line.trim().is_empty()
    }

    pub(super) fn lose(&mut self, at: SourceLine<'a>, detail: impl Into<Cow<'static, str>>) {
        self.losses.push(Problem::new(at, detail.into()));
    }

    /// Reads up to what ends this part, or the end of the passage.
    pub(super) fn items(&mut self, until: Until) -> Vec<Item<'a>> {
        let mut items = Items::default();
        if self.levels == MAX_NESTING {
            let detail = "This passage has too many nested levels. Split it into smaller passages.";
            self.problems.push(Problem::new(self.at(), detail));
            self.offset = self.body.text.len();
            return Vec::new();
        }
        self.levels += 1;
        while !self.rest().is_empty() && !self.ends(until) {
            let is_read = self.common(&mut items)
                || match self.format {
                    Format::SugarCube => sugarcube::read(self, &mut items),
                    Format::Harlowe => harlowe::read(self, &mut items),
                    Format::Recite => self.exported(&mut items),
                    Format::Other => self.code(&mut items),
                };
            if !is_read {
                self.character(&mut items);
            }
        }
        self.levels -= 1;
        items.finish()
    }

    /// Reads `text`, which is on the line at `at`, in the same story format.
    pub(super) fn label(&mut self, at: SourceLine<'a>, text: &'a str) -> Vec<Item<'a>> {
        let mut reader = Reader::new(self.format, Body::within(at, text));
        reader.levels = self.levels;
        let items = reader.items(Until::End);
        self.losses.append(&mut reader.losses);
        items
    }

    fn ends(&self, until: Until) -> bool {
        match until {
            Until::End => false,
            Until::Hook => self.rest().starts_with(']'),
            Until::Collapsed => self.rest().starts_with('}'),
            Until::Macro(names) => sugarcube::Macro::read(self.rest())
                .is_some_and(|found| names.contains(&found.whole_name)),
        }
    }

    pub(super) fn character(&mut self, items: &mut Items<'a>) {
        if let Some(character) = self.rest().chars().next() {
            let len = character.len_utf8();
            items.text(self.at(), &self.rest()[..len]);
            self.offset += len;
        }
    }

    /// Reads what's the same in every story format.
    fn common(&mut self, items: &mut Items<'a>) -> bool {
        let at = self.at();
        let rest = self.rest();
        match rest.as_bytes()[0] {
            b'\n' | b'\r' => self.line_end(at, items),
            b'\\' if line_end(&rest[1..]) > 0 => self.offset += 1 + line_end(&rest[1..]),
            b'<' if rest.starts_with("<!--") => self.comment(items, "<!--", "-->"),
            b'<' => return html::read(self, items),
            b'&' => match html::entity(rest) {
                Some((text, len)) => {
                    items.text(at, &text);
                    self.offset += len;
                }
                None => return false,
            },
            b'[' => return link::read(self, items),
            b'\'' | b'/' | b'*' | b'_' | b'=' | b'~' | b'^' => return self.style(items),
            _ => return false,
        }
        true
    }

    fn line_end(&mut self, at: SourceLine<'a>, items: &mut Items<'a>) {
        let len = line_end(self.rest());
        self.offset += len.max(1);
        if len == 0 {
            return;
        }
        // A backslash joins two lines from either side.
        if let Some(after) = self.rest().strip_prefix('\\')
            && line_end(after) == 0
        {
            self.offset += 1;
        } else if self.joins_lines {
            items.text(at, " ");
        } else {
            self.new_line(at, items);
        }
    }

    /// Ends a line, with the styles that go on after it closed and opened again.
    pub(super) fn new_line(&self, at: SourceLine<'a>, items: &mut Items<'a>) {
        let style = |opens| move |name: &&'static str| ItemKind::Style { name, opens };
        for kind in self.styles.iter().rev().map(style(false)) {
            items.push(at, kind);
        }
        items.push(at, ItemKind::Break);
        for kind in self.styles.iter().map(style(true)) {
            items.push(at, kind);
        }
    }

    /// Reads a comment, with an item for each of its lines.
    pub(super) fn comment(&mut self, items: &mut Items<'a>, open: &str, close: &str) {
        let inner = &self.rest()[open.len()..];
        let end = inner.find(close);
        let comment = &inner[..end.unwrap_or(inner.len())];
        for line in comment.split_inclusive('\n') {
            if !line.trim().is_empty() {
                items.push(self.at(), ItemKind::Comment(line.trim()));
            }
            self.offset += line.len();
        }
        self.offset += open.len() + end.map_or(0, |_| close.len());
    }

    /// Reads a mark that turns a style on or off.
    fn style(&mut self, items: &mut Items<'a>) -> bool {
        let rest = self.rest();
        let marks: &[(&str, &'static str)] = match self.format {
            Format::SugarCube => sugarcube::STYLES,
            Format::Harlowe => harlowe::STYLES,
            Format::Recite => &[],
            Format::Other => &[("**", "b"), ("__", "b"), ("*", "i"), ("_", "i")],
        };
        let Some((mark, name)) = marks.iter().find(|(mark, _)| rest.starts_with(mark)) else {
            return false;
        };
        let after = &rest[mark.len()..];
        let is_address = *mark == "//" && self.body.text[..self.offset].ends_with(':');
        let is_word = mark.len() == 1 && !is_beside_word(self.body.text, self.offset);
        let opens = !self.styles.contains(name);
        let is_closed = || {
            let end = after.find(mark);
            end.is_some_and(|end| end > 0 && (mark.len() > 1 || !after[..end].contains('\n')))
        };
        if is_address || is_word || opens && !is_closed() {
            // All of the mark, so that half of it isn't read as another.
            items.text(self.at(), mark);
            self.offset += mark.len();
            return true;
        }
        self.turn(items, name, opens);
        self.offset += mark.len();
        true
    }

    pub(super) fn turn(&mut self, items: &mut Items<'a>, name: &'static str, opens: bool) {
        if opens {
            self.styles.push(name);
        } else {
            self.styles.retain(|style| *style != name);
        }
        items.push(self.at(), ItemKind::Style { name, opens });
    }

    /// Reads what an export writes that's more than text.
    fn exported(&mut self, items: &mut Items<'a>) -> bool {
        let rest = self.rest();
        if let Some(len) = variable_len(rest).filter(|_| rest.starts_with('$')) {
            items.push(self.at(), ItemKind::Show(&rest[..len]));
            self.offset += len;
            return true;
        }
        let is_invisible = rest.starts_with(ZERO_WIDTH_SPACE);
        if is_invisible {
            self.offset += ZERO_WIDTH_SPACE.len_utf8();
        }
        is_invisible
    }

    /// Reads code for a story format that Recite doesn't know.
    fn code(&mut self, items: &mut Items<'a>) -> bool {
        const PAIRS: [(&str, &str); 2] = [("<%", "%>"), ("{", "}")];
        let rest = self.rest();
        let pair = PAIRS.iter().find(|(open, _)| rest.starts_with(open));
        let len = match pair.and_then(|(_, close)| Some(rest.find(close)? + close.len())) {
            Some(len) => len,
            // Chapbook has modifiers on lines of their own.
            None if rest.starts_with('[') && self.is_line_start() => {
                let line = rest.lines().next().unwrap_or_default();
                if !line.trim_end().ends_with(']') {
                    return false;
                }
                line.len()
            }
            None => return false,
        };
        let at = self.at();
        self.offset += len;
        let detail = "Recite only reads code for SugarCube and Harlowe. Write this in Recite.";
        items.add(Item {
            at,
            last: self.last(),
            kind: ItemKind::Unsupported(detail.into()),
        });
        true
    }
}

/// How long the line ending at the start of `text` is.
fn line_end(text: &str) -> usize {
    match text.as_bytes() {
        [b'\r', b'\n', ..] => 2,
        [b'\n', ..] => 1,
        _ => 0,
    }
}

/// Whether the character at `offset` is right before or after a word, and not inside one.
fn is_beside_word(text: &str, offset: usize) -> bool {
    let is_space = |character: Option<char>| character.is_none_or(char::is_whitespace);
    let before = text[..offset].chars().next_back();
    let after = text[offset..].chars().nth(1);
    is_space(before) != is_space(after)
        || !is_space(before) && before.is_some_and(|before| !before.is_alphanumeric())
        || !is_space(after) && after.is_some_and(|after| !after.is_alphanumeric())
}
