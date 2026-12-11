//! The nested parts of a source file and the lines each spans, for outlines and folding.
//!
//! Recite nests by indentation: a choice, branch or line owns the following lines indented deeper
//! than its header, comments included, and a block runs to the next block. The lowered source model names each part
//! but records only where it starts, so the extents come from the line-by-line syntax tree.

use std::collections::BTreeMap;

use recite_core::ast::Statement;
use recite_core::source_lines;

use crate::{Parse, ReciteSyntaxKind};

/// What an outline item is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutlineKind {
    Block,
    Line,
    Choice,
    If,
    Else,
    Match,
    Case,
}

/// One part of a source file, with the parts nested inside it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutlineItem {
    pub kind: OutlineKind,
    /// The block name, the first line of a line's or choice's prose, or a branch's header text.
    pub name: String,
    /// A line's or choice's stable ID, without the `@`.
    pub id: Option<String>,
    /// A line's speaker, when it names one.
    pub speaker: Option<String>,
    /// One-based line of the header.
    pub first_line: u32,
    /// One-based last line the item owns, not counting trailing blank lines.
    pub last_line: u32,
    pub children: Vec<OutlineItem>,
}

impl OutlineItem {
    /// Visits this item and everything nested in it, in source order.
    pub fn visit(&self, visitor: &mut impl FnMut(&OutlineItem)) {
        visitor(self);
        for child in &self.children {
            child.visit(visitor);
        }
    }
}

/// The blocks of `source`, each with the lines, choices and branches nested inside it.
#[must_use]
pub fn source_outline(source: &str) -> Vec<OutlineItem> {
    let parsed = crate::parse("outline", source);
    let rows = Rows::new(source, &parsed);
    let names = names(&parsed);
    let mut flat = Vec::new();
    for (index, row) in rows.rows.iter().enumerate() {
        let Some(kind) = row.kind.and_then(outline_kind) else {
            continue;
        };
        let last = rows.last_owned(index, kind);
        let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let named = names.get(&line);
        flat.push(OutlineItem {
            kind,
            name: named
                .map(|named| named.name.clone())
                .unwrap_or_else(|| row.text.trim().to_owned()),
            id: named.and_then(|named| named.id.clone()),
            speaker: named.and_then(|named| named.speaker.clone()),
            first_line: line,
            last_line: u32::try_from(last + 1).unwrap_or(u32::MAX),
            children: Vec::new(),
        });
    }
    nest(flat)
}

fn outline_kind(kind: ReciteSyntaxKind) -> Option<OutlineKind> {
    Some(match kind {
        ReciteSyntaxKind::Block => OutlineKind::Block,
        ReciteSyntaxKind::Line => OutlineKind::Line,
        ReciteSyntaxKind::Choice => OutlineKind::Choice,
        ReciteSyntaxKind::If => OutlineKind::If,
        ReciteSyntaxKind::Else => OutlineKind::Else,
        ReciteSyntaxKind::Match => OutlineKind::Match,
        ReciteSyntaxKind::Case => OutlineKind::Case,
        _ => return None,
    })
}

/// Each source line with its indentation and the kind of syntax node that starts on it.
struct Rows<'a> {
    rows: Vec<Row<'a>>,
}

struct Row<'a> {
    text: &'a str,
    indent: usize,
    kind: Option<ReciteSyntaxKind>,
}

impl<'a> Rows<'a> {
    fn new(source: &'a str, parsed: &Parse) -> Self {
        let mut starts = Vec::new();
        let mut rows = Vec::new();
        let mut offset = 0;
        for (text, terminator) in source_lines(source) {
            starts.push(offset);
            offset += text.len() + terminator.len();
            rows.push(Row {
                text,
                indent: text.len() - text.trim_start().len(),
                kind: None,
            });
        }
        for node in parsed.syntax().children() {
            let start = usize::from(node.text_range().start());
            let line = starts.partition_point(|&line_start| line_start <= start) - 1;
            rows[line].kind.get_or_insert(node.kind());
        }
        Self { rows }
    }

    fn is_blank(&self, index: usize) -> bool {
        self.rows[index].text.trim().is_empty()
    }

    /// The last row the item headed at `index` owns.
    fn last_owned(&self, index: usize, kind: OutlineKind) -> usize {
        let header = &self.rows[index];
        let mut last = index;
        for (next, row) in self.rows.iter().enumerate().skip(index + 1) {
            if self.is_blank(next) {
                continue;
            }
            // A block runs to the next block; anything else owns what is indented deeper than
            // its header, as the parser reads a body.
            let owned = row.kind != Some(ReciteSyntaxKind::Block)
                && (kind == OutlineKind::Block || row.indent > header.indent);
            if !owned {
                break;
            }
            last = next;
        }
        last
    }
}

/// Nests items by the lines they own; each item's children are the items inside its extent.
fn nest(flat: Vec<OutlineItem>) -> Vec<OutlineItem> {
    let mut roots = Vec::new();
    let mut open: Vec<OutlineItem> = Vec::new();
    for item in flat {
        while open.last().is_some_and(|parent| {
            item.kind == OutlineKind::Block || item.first_line > parent.last_line
        }) {
            if let Some(closed) = open.pop() {
                adopt(&mut open, &mut roots, closed);
            }
        }
        open.push(item);
    }
    while let Some(closed) = open.pop() {
        adopt(&mut open, &mut roots, closed);
    }
    roots
}

fn adopt(open: &mut [OutlineItem], roots: &mut Vec<OutlineItem>, item: OutlineItem) {
    match open.last_mut() {
        Some(parent) => parent.children.push(item),
        None => roots.push(item),
    }
}

/// What the lowered model says about the item headed on a line.
struct Named {
    name: String,
    id: Option<String>,
    speaker: Option<String>,
}

fn names(parsed: &Parse) -> BTreeMap<u32, Named> {
    let lowered = parsed.lower_source_file();
    let mut names = BTreeMap::new();
    for block in &lowered.source_file.blocks {
        names.insert(
            block.span.start.line(),
            Named {
                name: block.id.as_str().to_owned(),
                id: None,
                speaker: None,
            },
        );
        for statement in &block.statements {
            statement.visit_depth_first(&mut |statement| match statement {
                Statement::Line(line) => {
                    names.insert(
                        line.span.start.line(),
                        Named {
                            name: first_line(&line.source_text.text),
                            id: line.id.as_ref().map(|id| id.as_str().to_owned()),
                            speaker: line
                                .speaker
                                .as_ref()
                                .map(|speaker| speaker.as_str().to_owned()),
                        },
                    );
                }
                Statement::Choice(choice) => {
                    names.insert(
                        choice.span.start.line(),
                        Named {
                            name: first_line(&choice.source_text.text),
                            id: choice.id.as_ref().map(|id| id.as_str().to_owned()),
                            speaker: None,
                        },
                    );
                }
                _ => {}
            });
        }
    }
    names
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_owned()
}

#[cfg(test)]
mod tests;
