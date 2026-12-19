//! A script as Markdown: a heading per block, speakers in capitals, and the lines under a branch
//! quoted one level deeper.

use std::fmt::Write as _;

use super::rows::{Document, Row, Target, Voice};

pub(super) fn render(document: &Document) -> String {
    let mut out = format!("# {}\n", escape(&document.title));
    if let Some(language) = &document.language {
        let _ = write!(out, "\n{}\n", escape(language));
    }
    let mut previous = 0;
    for row in &document.rows {
        let depth = row.depth();
        // A quote prefix on the blank line keeps a branch's rows in one quote.
        let _ = writeln!(out, "{}", quote(previous.min(depth)).trim_end());
        previous = depth;
        let prefix = quote(depth);
        let text = match row {
            Row::Block { id, location } => format!("## {}\n\n`{location}`", escape(id)),
            Row::Line {
                voice,
                direction,
                text,
                untranslated,
                id,
                ..
            } => {
                let mut said = String::new();
                if let Voice::Speaker(speaker) = voice {
                    let _ = write!(said, "**{}** ", escape(&speaker.to_uppercase()));
                }
                if let Some(direction) = direction {
                    let _ = write!(said, "*({})*", escape(direction));
                }
                if !said.is_empty() {
                    // A backslash at the end of a line breaks it without a paragraph.
                    said = format!("{}\\\n", said.trim_end());
                }
                let text = match voice {
                    Voice::Unspoken => format!("*{}*", escape(text)),
                    Voice::Speaker(_) | Voice::Continuing(_) => escape(text),
                };
                let _ = write!(said, "{text}{} `{id}`", aside(untranslated.as_deref()));
                said
            }
            Row::Cue { text, .. } => format!("*{}*", escape(text)),
            Row::Jump { target, .. } => format!("→ {}", target_text(target)),
            Row::Choice {
                number,
                text,
                untranslated,
                requires,
                target,
                id,
                ..
            } => format!(
                "{number}. {}{}{} → {} `{id}`",
                escape(text),
                aside(untranslated.as_deref()),
                aside(requires.as_deref()),
                target_text(target),
            ),
        };
        for line in text.lines() {
            if line.is_empty() {
                let _ = writeln!(out, "{}", prefix.trim_end());
            } else {
                let _ = writeln!(out, "{prefix}{line}");
            }
        }
    }
    out
}

fn quote(depth: usize) -> String {
    "> ".repeat(depth)
}

/// A parenthetical after a row's text.
fn aside(text: Option<&str>) -> String {
    text.map(|text| format!(" *({})*", escape(text)))
        .unwrap_or_default()
}

fn target_text(target: &Target) -> String {
    match target {
        Target::Block(block) => format!("[{}](#{})", escape(block), anchor(block)),
        Target::Omitted(block) | Target::End(block) => escape(block),
    }
}

/// The anchor GitHub and other renderers give a block's heading: lowercase, with punctuation other
/// than `-` and `_` dropped.
fn anchor(id: &str) -> String {
    id.chars()
        .filter(|character| character.is_alphanumeric() || matches!(character, '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Backslash-escapes the characters Markdown would read as markup, and a start that would open a
/// list or underline a heading.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    for (index, character) in text.char_indices() {
        let opens_block = (index == 0 && matches!(character, '-' | '+' | '='))
            || (digits > 0 && index == digits && matches!(character, '.' | ')'));
        if opens_block
            || matches!(
                character,
                '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '&'
            )
        {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}
