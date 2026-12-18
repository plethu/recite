//! Scrambled layouts of canonical source, for checking that formatting restores them.

use proptest::prelude::*;

/// How to disturb a canonical source's layout without changing what it means: wider or narrower
/// nesting, a shifted block body, wider gaps after markers and between plain header fields,
/// trailing spaces after statements other than comments, longer blank-line runs, CRLF line endings
/// and a missing final newline. Prose text and blank lines inside prose are never touched.
#[derive(Clone, Debug)]
pub struct Scramble {
    pub indent_unit: usize,
    pub body_offset: usize,
    pub gap: usize,
    pub trailing: usize,
    pub extra_blank: usize,
    pub crlf: bool,
    pub final_newline: bool,
}

pub fn scramble() -> impl Strategy<Value = Scramble> {
    (
        1usize..=4,
        0usize..=3,
        1usize..=3,
        0usize..=2,
        0usize..=2,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(indent_unit, body_offset, gap, trailing, extra_blank, crlf, final_newline)| {
                Scramble {
                    indent_unit,
                    body_offset,
                    gap,
                    trailing,
                    extra_blank,
                    crlf,
                    final_newline,
                }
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
        let mut out = vec![String::new(); self.extra_blank];
        let mut in_blocks = false;
        for (index, line) in lines.iter().enumerate() {
            let content = line.trim_start_matches(' ');
            if content.is_empty() {
                out.push(String::new());
                if next_is_statement(&lines[index + 1..]) {
                    out.extend(std::iter::repeat_n(String::new(), self.extra_blank));
                }
                continue;
            }
            let level = (line.len() - content.len()) / 2;
            let marker = statement_marker(content);
            if marker == Some("::") {
                in_blocks = true;
                out.push(self.widened("::", content));
                continue;
            }
            let indent = if in_blocks {
                self.body_offset + level * self.indent_unit
            } else {
                0
            };
            let text = match marker {
                // A comment's text keeps trailing spaces, so adding them would change it.
                Some("#") => content.to_owned(),
                Some(marker) => self.widened(marker, content),
                None => content.to_owned(),
            };
            out.push(" ".repeat(indent) + &text);
        }
        out.extend(std::iter::repeat_n(String::new(), self.extra_blank));
        let newline = if self.crlf { "\r\n" } else { "\n" };
        let mut text = out.join(newline);
        if self.final_newline {
            text.push_str(newline);
        }
        text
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
        let gap = " ".repeat(self.gap);
        let rest = &content[marker.len()..];
        let widened = match marker {
            // The gap after the marker, and after an effect's mode; the call keeps its spacing.
            "!" | ":if" | ":else" | ":match" => {
                let fields = if marker == "!" { 2 } else { 1 };
                rest.splitn(fields + 1, ' ').collect::<Vec<_>>().join(&gap)
            }
            // Plain fields; quoted, bracketed and parenthesised values keep their spacing.
            _ if !rest.contains(['"', '[', '(']) => rest.replace(' ', &gap),
            _ => rest.replacen(' ', &gap, 1),
        };
        format!("{marker}{widened}{}", " ".repeat(self.trailing))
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
