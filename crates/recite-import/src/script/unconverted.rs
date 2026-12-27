//! What's said in the passages that are left to convert.
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use recite_core::schema::ProjectSchema;

use super::speakers::Speakers;
use super::text::Tags;
use super::{Spoken, Tool, provenance};
use crate::ids::normalised_original;
use crate::{ImportError, ImportFile, ImportReport, ImportedSource, Location, Provenance};
use crate::{SourceMapping, UnconvertedText};

pub(crate) fn unconverted_text(
    tool: &Tool,
    report: &ImportReport,
    files: &[ImportFile<'_>],
    schema: Option<&ProjectSchema>,
) -> Result<Vec<UnconvertedText>, ImportError> {
    let mut speakers = Speakers::new(false);
    let mut said = Vec::new();
    let scripts = (tool.parse)(files, &Tags::default());
    for (file, script) in files.iter().zip(&scripts) {
        let imported = report.files.iter();
        let imported = imported.filter(|imported| imported.file == file.source_id);
        let left = imported.flat_map(left_lines).collect::<BTreeSet<_>>();
        let lines = script.nodes.iter().flat_map(|node| &node.lines).copied();
        let lines = lines
            .filter(|line| u32::try_from(line.line_number).is_ok_and(|line| left.contains(&line)))
            .collect::<Vec<_>>();
        for Spoken {
            at,
            id,
            original,
            text,
        } in (tool.spoken)(&lines)
        {
            let provenance = provenance(file.source_id, &[at])?;
            let id = id.as_deref().and_then(normalised_original);
            let speaker = text.as_ref().and_then(|text| text.speaker.as_deref());
            said.push(UnconvertedText {
                provenance,
                id: id.map(|id| id.as_str().to_owned()),
                speaker: speaker.map(|name| speakers.id(name, schema).0),
                text: text.map(|text| match text.plural {
                    Some(plural) => format!("{}\n| {}", text.text, plural.text),
                    None => text.text,
                }),
                original: original.to_owned(),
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
