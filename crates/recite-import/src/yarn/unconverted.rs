//! What's said in the passages that are left to convert.
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use recite_core::schema::ProjectSchema;

use super::scan::{expression_len, text_end};
use super::speakers::Speakers;
use super::text::{self, Tags};
use super::{provenance, reader};
use crate::ids::normalised_original;
use crate::{ImportError, ImportFile, ImportReport, ImportedSource, Location, Provenance};
use crate::{SourceMapping, UnconvertedText};

pub(crate) fn unconverted_text(
    report: &ImportReport,
    files: &[ImportFile<'_>],
    schema: Option<&ProjectSchema>,
) -> Result<Vec<UnconvertedText>, ImportError> {
    let mut speakers = Speakers::new(false);
    let tags = Tags::default();
    let mut said = Vec::new();
    for file in files {
        let imported = report.files.iter();
        let imported = imported.filter(|imported| imported.file == file.source_id);
        let left = imported.flat_map(left_lines).collect::<BTreeSet<_>>();
        for line in reader::parse(file.source)
            .nodes
            .iter()
            .flat_map(|node| &node.lines)
        {
            let provenance = provenance(file.source_id, &[*line])?;
            if !lines(&provenance).is_some_and(|lines| left.contains(lines.start())) {
                continue;
            }
            let Some((id, source)) = spoken(line.text) else {
                continue;
            };
            let read = text::read(source, &tags)
                .or_else(|_| text::read(&with_variables(source), &tags))
                .ok();
            let speaker = read.as_ref().and_then(|read| read.speaker.as_deref());
            said.push(UnconvertedText {
                provenance,
                id,
                speaker: speaker.map(|name| speakers.id(name, schema).0),
                text: read.map(|read| match read.plural {
                    Some(plural) => format!("{}\n| {}", read.text, plural.text),
                    None => read.text,
                }),
                original: source.to_owned(),
            });
        }
    }
    Ok(said)
}

/// The lines of a file that are left to convert.
fn left_lines(file: &ImportedSource) -> impl Iterator<Item = u32> {
    let mappings = file.mappings.iter();
    let left = mappings.filter(|mapping| mapping.construct == SourceMapping::TODO);
    left.filter_map(|mapping| lines(&mapping.provenance))
        .flatten()
}

fn lines(provenance: &Provenance) -> Option<RangeInclusive<u32>> {
    match &provenance.location {
        Location::Text { span } => Some(span.start.line()..=span.end.unwrap_or(span.start).line()),
        _ => None,
    }
}

/// The ID and text of a line that says something.
fn spoken(line: &str) -> Option<(Option<String>, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with("//") || line.starts_with("<<") {
        return None;
    }
    let option = line.strip_prefix("->").or_else(|| line.strip_prefix("=>"));
    let line = option.unwrap_or(line).trim_start();
    let (text, after) = line.split_at(text_end(line));
    let tags = after.split("//").next().unwrap_or_default();
    let id = tags
        .split(|character: char| character == '#' || character.is_whitespace())
        .find_map(|tag| tag.strip_prefix("line:"))
        .and_then(normalised_original);
    Some((id.map(|id| id.as_str().to_owned()), text.trim_end()))
}

/// `text` with a variable for each expression, which Recite can read wherever it can't work the
/// expression out.
fn with_variables(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let len = match character {
            '{' => {
                written.push_str("{$value}");
                rest = &rest[expression_len(rest)..];
                continue;
            }
            '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            _ => character.len_utf8(),
        };
        written.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    written
}
