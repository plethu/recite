//! `recite import --check`: whether a project still has every line and choice of the files it was
//! imported from, for once its `# TODO:` comments have been converted by hand.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use recite_config::discover_project;
use recite_core::ast::Statement;
use recite_core::schema::ProjectSchema;
use recite_import::{ImportStatus, Location, Provenance, unconverted_text};
use recite_parser::parse;
use recite_ui::UiArg;

use super::{Converted, Family, ImportArgs, Inputs, convert, read_mapping, summary};
use crate::diagnostics::{Subject, report_success};
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

/// A line or choice in Recite source.
struct Spoken {
    place: String,
    id: Option<String>,
    /// With a line's plural after `| `.
    text: String,
}

/// A line or choice in the files that were imported.
struct Original {
    place: String,
    id: Option<String>,
    /// Unknown when Recite can't read it.
    text: Option<String>,
}

pub(super) fn run(
    args: &ImportArgs,
    project: &Path,
    schema: Option<&ProjectSchema>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let family = Family::resolve(args.from, &args.inputs)?;
    let mapping = args.mapping.as_deref().map(read_mapping).transpose()?;
    // The same files give the same IDs each time.
    let converted = convert(&args.inputs, family, mapping.as_ref(), schema, None)?;
    if converted.report.status == ImportStatus::Invalid {
        let Converted { report, inputs } = &converted;
        summary::review(stderr, messages, report, inputs, None)?;
        return Err(CliError::Diagnostics);
    }
    let originals = originals(&converted)?;
    let mut project = Project::read(project)?;
    let mut is_same = true;
    for original in &originals {
        let (line, is_problem) = match project.find(original) {
            Found::Same => continue,
            Found::Missing => (missing(messages, original), true),
            Found::Changed(spoken) => {
                let args = [
                    ("place", UiArg::from(spoken.place.as_str())),
                    ("text", UiArg::from(spoken.text.as_str())),
                    ("original", UiArg::from(original.place.as_str())),
                    (
                        "original_text",
                        UiArg::from(original.text.as_deref().unwrap_or_default()),
                    ),
                ];
                (messages.format(MsgId::CliImportCheckChanged, args), true)
            }
            Found::Unknown => {
                let args = [("place", original.place.as_str())];
                (messages.format(MsgId::CliImportCheckUnknown, args), false)
            }
        };
        writeln!(stderr, "{line}")?;
        is_same &= !is_problem;
    }
    if !is_same {
        return Err(CliError::Diagnostics);
    }
    let same = messages.format(MsgId::CliImportCheckSame, [("count", originals.len())]);
    report_success(stderr, messages, Subject::Message(same))
}

fn missing(messages: &Messages, original: &Original) -> String {
    let place = UiArg::from(original.place.as_str());
    let text = UiArg::from(original.text.as_deref().unwrap_or_default());
    match &original.id {
        Some(id) => messages.format(
            MsgId::CliImportCheckMissingId,
            [
                ("place", place),
                ("id", UiArg::from(id.as_str())),
                ("text", text),
            ],
        ),
        None => messages.format(
            MsgId::CliImportCheckMissing,
            [("place", place), ("text", text)],
        ),
    }
}

/// Every line and choice of the files, with the ones that Recite converted first.
fn originals(converted: &Converted) -> Result<Vec<Original>, CliError> {
    let Converted { report, inputs } = converted;
    let mut originals = Vec::new();
    for file in &report.files {
        let mappings = file.mappings.iter();
        let places = mappings
            .filter(|mapping| matches!(mapping.construct.as_str(), "line" | "choice"))
            .map(|mapping| (mapping.generated_id.as_str(), &mapping.provenance))
            .collect::<BTreeMap<_, _>>();
        for spoken in spoken(&file.path, &file.source) {
            let provenance = spoken.id.as_deref().and_then(|id| places.get(id));
            originals.push(Original {
                place: provenance.map_or(spoken.place, |provenance| place(inputs, provenance)),
                id: spoken.id,
                text: Some(spoken.text),
            });
        }
    }
    let left = unconverted_text(report, &inputs.files()).map_err(CliError::Import)?;
    originals.extend(left.into_iter().map(|left| Original {
        place: place(inputs, &left.provenance),
        id: left.id,
        text: left.text,
    }));
    Ok(originals)
}

fn place(inputs: &Inputs, provenance: &Provenance) -> String {
    let file = &provenance.file;
    let path = inputs
        .path_of(file)
        .map_or_else(|| file.clone(), display_path);
    match &provenance.location {
        Location::Text { span } => format!("{path}:{}", span.start.line()),
        Location::Json { pointer } => format!("{path}#{pointer}"),
        Location::Csv { row, .. } => format!("{path}:{row}"),
        _ => path,
    }
}

fn spoken(path: &str, source: &str) -> Vec<Spoken> {
    let mut found = Vec::new();
    let file = parse(path, source).lower_source_file().source_file;
    file.visit_statements_depth_first(&mut |statement| {
        let (id, text, span) = match statement {
            Statement::Line(line) => {
                let text = match &line.plural_source_text {
                    Some(plural) => format!("{}\n| {}", line.source_text.text, plural.text),
                    None => line.source_text.text.clone(),
                };
                (line.id.as_ref().map(ToString::to_string), text, &line.span)
            }
            Statement::Choice(choice) => (
                choice.id.as_ref().map(ToString::to_string),
                choice.source_text.text.clone(),
                &choice.span,
            ),
            _ => return,
        };
        found.push(Spoken {
            place: format!("{path}:{}", span.start.line()),
            id,
            text,
        });
    });
    found
}

enum Found<'a> {
    Same,
    Missing,
    /// The line with the same ID says something else.
    Changed(&'a Spoken),
    Unknown,
}

struct Project {
    spoken: Vec<Spoken>,
    /// Which of `spoken` stand for an original already.
    is_found: Vec<bool>,
}

impl Project {
    fn read(folder: &Path) -> Result<Self, CliError> {
        let report =
            discover_project(folder).map_err(|source| CliError::ProjectDiscovery { source })?;
        let spoken = report
            .files()?
            .documents()
            .iter()
            .flat_map(|document| {
                let path = folder.join(document.key().as_str());
                spoken(&display_path(&path), document.text())
            })
            .collect::<Vec<_>>();
        Ok(Self {
            is_found: vec![false; spoken.len()],
            spoken,
        })
    }

    fn find(&mut self, original: &Original) -> Found<'_> {
        let Some(text) = original.text.as_deref().map(shape) else {
            return Found::Unknown;
        };
        let has_id = |spoken: &Spoken| original.id.is_some() && spoken.id == original.id;
        let found = match self.spoken.iter().position(has_id) {
            Some(index) if !self.is_found[index] => Some(index),
            None if original.id.is_some() => None,
            // Two of the original lines can have one ID.
            _ => (0..self.spoken.len())
                .find(|index| !self.is_found[*index] && shape(&self.spoken[*index].text) == text),
        };
        let Some(index) = found else {
            return Found::Missing;
        };
        self.is_found[index] = true;
        let spoken = &self.spoken[index];
        if shape(&spoken.text) == text {
            Found::Same
        } else {
            Found::Changed(spoken)
        }
    }
}

/// `text` without the names of its placeholders, which can change when it's converted by hand.
fn shape(text: &str) -> String {
    let mut shape = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        shape.push(character);
        match character {
            '\\' => shape.extend(characters.next()),
            '{' => shape.extend(characters.find(|character| *character == '}')),
            _ => {}
        }
    }
    shape
}
