//! What's said in the passages that are left to convert.
use super::scan::{expression_len, text_end};
use super::text::{self, Tags};
use super::{provenance, reader};
use crate::ids::normalised_original;
use crate::{ImportError, ImportFile, ImportReport, ImportedSource, Location, Provenance};
use crate::{SourceMapping, UnconvertedText};

pub(crate) fn unconverted_text(
    report: &ImportReport,
    files: &[ImportFile<'_>],
) -> Result<Vec<UnconvertedText>, ImportError> {
    let mut said = Vec::new();
    for file in files {
        let imported = report.files.iter();
        let imported = imported.filter(|imported| imported.file == file.source_id);
        let left = imported.flat_map(passages).collect::<Vec<_>>();
        for node in reader::parse(file.source).nodes {
            for line in node.lines {
                let provenance = provenance(file.source_id, &[line])?;
                if left.iter().any(|passage| contains(passage, &provenance))
                    && let Some((id, text)) = spoken(line.text)
                {
                    said.push(UnconvertedText {
                        provenance,
                        id,
                        text,
                    });
                }
            }
        }
    }
    Ok(said)
}

fn passages(file: &ImportedSource) -> impl Iterator<Item = &Provenance> {
    let mappings = file.mappings.iter();
    let left = mappings.filter(|mapping| mapping.construct == SourceMapping::TODO);
    left.map(|mapping| &mapping.provenance)
}

fn contains(passage: &Provenance, line: &Provenance) -> bool {
    let (Location::Text { span: passage }, Location::Text { span: line }) =
        (&passage.location, &line.location)
    else {
        return false;
    };
    let last = passage.end.unwrap_or(passage.start);
    (passage.start.line()..=last.line()).contains(&line.start.line())
}

/// The ID and text of a line that says something.
fn spoken(line: &str) -> Option<(Option<String>, Option<String>)> {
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
    let tags = Tags::default();
    let read = text::read(text.trim_end(), &tags)
        .or_else(|_| text::read(&with_variables(text.trim_end()), &tags));
    let text = read.ok().map(|read| match read.plural {
        Some(plural) => format!("{}\n| {}", read.text, plural.text),
        None => read.text,
    });
    Some((id.map(|id| id.as_str().to_owned()), text))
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
