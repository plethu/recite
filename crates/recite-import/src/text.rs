use crate::builder::Builder;
use crate::diagnostics::ImportIssue;
use crate::{ImportError, ImportRequest, Location};

mod twee;

struct Line<'a> {
    line_number: usize,
    text: &'a str,
}
struct Node<'a> {
    name: &'a str,
    header: Line<'a>,
    lines: Vec<Line<'a>>,
}

pub(super) fn read(
    request: &ImportRequest<'_>,
    source: &str,
    builder: &mut Builder<'_>,
) -> Result<(), ImportError> {
    if request.mapping.is_some() {
        return builder.issue(
            ImportIssue::Invalid,
            builder.provenance(Location::Document, "mapping"),
            "mapping",
            "Field mappings apply only to JSON/CSV.",
        );
    }
    twee::read(source, builder)
}

fn unsupported_node(
    node: &Node<'_>,
    builder: &mut Builder<'_>,
    reason: &str,
) -> Result<(), ImportError> {
    builder.issue(
        ImportIssue::Unsupported,
        builder.text_provenance(node.header.line_number, node.header.text)?,
        "block",
        reason,
    )?;
    for line in &node.lines {
        if !line.text.trim().is_empty() {
            builder.issue(ImportIssue::Unsupported, builder.text_provenance(line.line_number, line.text)?, "held_back", "Block contains unsupported syntax; migrate it as a whole to preserve control flow.")?;
        }
    }
    Ok(())
}

fn plain(text: &str) -> bool {
    !text.is_empty() && !text.contains("''") && text.chars().all(plain_character)
}

fn plain_character(character: char) -> bool {
    ![
        '{', '}', '[', ']', '\\', '<', '>', '#', '$', '\t', '*', '_', '~', '@', '/', '^', '%', '|',
        '&', '`',
    ]
    .contains(&character)
}
