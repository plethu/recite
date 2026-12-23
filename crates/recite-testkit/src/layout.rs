//! Scrambled layouts of canonical source, for checking that formatting restores them.

use proptest::prelude::*;

/// How to disturb a canonical source's layout without changing what it means: each body nested by
/// its own width, tabs mixed into indentation, a shifted block body, indented block headers and
/// leading comments, wider gaps after markers and between plain header fields, trailing spaces,
/// whitespace on blank lines, longer blank-line runs, CRLF line endings and a missing final
/// newline. Prose text and blank lines inside prose keep their place.
#[derive(Clone, Debug)]
pub struct Scramble {
    /// How much deeper than its header each new body goes, taken in turn and repeated.
    pub body_indents: Vec<usize>,
    pub body_offset: usize,
    pub header_indent: usize,
    pub tabs: bool,
    pub gap_width: usize,
    pub trailing_spaces: usize,
    pub blank_spaces: usize,
    pub extra_blank_lines: usize,
    pub crlf: bool,
    pub final_newline: bool,
}

pub fn scramble() -> impl Strategy<Value = Scramble> {
    (
        prop::collection::vec(1usize..=4, 1..=4),
        0usize..=3,
        0usize..=2,
        any::<bool>(),
        1usize..=3,
        0usize..=2,
        0usize..=2,
        0usize..=2,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(
                body_indents,
                body_offset,
                header_indent,
                tabs,
                gap_width,
                trailing_spaces,
                blank_spaces,
                extra_blank_lines,
                crlf,
                final_newline,
            )| Scramble {
                body_indents,
                body_offset,
                header_indent,
                tabs,
                gap_width,
                trailing_spaces,
                blank_spaces,
                extra_blank_lines,
                crlf,
                final_newline,
            },
        )
}

const STATEMENT_MARKERS: [&str; 10] = [
    "::", "->", ">", "?", "!", "#", ":if", ":else", ":match", ":case",
];

impl Scramble {
    /// `canonical` with this scramble applied. It must use LF line endings, two-space nesting and
    /// end with a newline.
    #[must_use]
    pub fn apply(&self, canonical: &str) -> String {
        let lines: Vec<&str> = canonical.lines().collect();
        let blank = " ".repeat(self.blank_spaces);
        let mut out = vec![blank.clone(); self.extra_blank_lines];
        let mut indents = self.body_indents.iter().copied().cycle();
        // The scrambled indentation of each open body, outermost first.
        let mut widths: Vec<usize> = Vec::new();
        let mut in_blocks = false;
        for (index, line) in lines.iter().enumerate() {
            let content = line.trim_start_matches(' ');
            if content.is_empty() {
                out.push(blank.clone());
                if next_is_statement(&lines[index + 1..]) {
                    out.extend(std::iter::repeat_n(blank.clone(), self.extra_blank_lines));
                }
                continue;
            }
            let level = (line.len() - content.len()) / 2;
            let marker = statement_marker(content);
            let text = match marker {
                Some(marker) => self.widened(marker, content),
                None => content.to_owned(),
            };
            let indent = if marker == Some("::") {
                in_blocks = true;
                widths.clear();
                self.header_indent
            } else if in_blocks {
                widths.truncate(level + 1);
                while widths.len() <= level {
                    let width = widths.last().map_or(self.body_offset, |header| {
                        header + indents.next().unwrap_or(1)
                    });
                    widths.push(width);
                }
                widths[level]
            } else {
                self.header_indent
            };
            out.push(self.indentation(indent) + &text);
        }
        out.extend(std::iter::repeat_n(blank, self.extra_blank_lines));
        let newline = if self.crlf { "\r\n" } else { "\n" };
        let mut text = out.join(newline);
        if self.final_newline {
            text.push_str(newline);
        }
        text
    }

    /// `width` columns of indentation; the parser counts a tab as one column.
    fn indentation(&self, width: usize) -> String {
        (0..width)
            .map(|column| {
                if self.tabs && column % 2 == 0 {
                    '\t'
                } else {
                    ' '
                }
            })
            .collect()
    }

    /// `canonical` with this scramble's line endings, which formatting keeps.
    #[must_use]
    pub fn line_endings(&self, canonical: &str) -> String {
        if self.crlf {
            canonical.replace('\n', "\r\n")
        } else {
            canonical.to_owned()
        }
    }

    /// A statement with wider gaps where the formatter normalises spacing, and trailing spaces.
    fn widened(&self, marker: &str, content: &str) -> String {
        let gap = " ".repeat(self.gap_width);
        let rest = &content[marker.len()..];
        let widened = match marker {
            // A comment's spacing after its marker is part of its text.
            "#" => rest.to_owned(),
            // The gap after the marker, and after an effect's mode; the call keeps its spacing.
            "!" | ":if" | ":else" | ":match" => {
                let fields = if marker == "!" { 2 } else { 1 };
                rest.splitn(fields + 1, ' ').collect::<Vec<_>>().join(&gap)
            }
            // Plain fields; quoted, bracketed and parenthesised values keep their spacing.
            _ if !rest.contains(['"', '[', '(']) => rest.replace(' ', &gap),
            _ => rest.replacen(' ', &gap, 1),
        };
        format!("{marker}{widened}{}", " ".repeat(self.trailing_spaces))
    }
}

/// The marker of a canonical statement line, which has a space after the marker whenever
/// anything follows it.
fn statement_marker(content: &str) -> Option<&'static str> {
    STATEMENT_MARKERS
        .into_iter()
        .find(|marker| content == *marker || content.starts_with(&format!("{marker} ")))
}

fn next_is_statement(rest: &[&str]) -> bool {
    rest.iter()
        .map(|line| line.trim_start_matches(' '))
        .find(|line| !line.is_empty())
        .is_some_and(|line| statement_marker(line).is_some())
}
