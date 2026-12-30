//! `recite import --check`: whether a project still has every line and choice of the script it was
//! imported from, for once its `# TODO:` comments have been converted by hand.
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use recite_config::discover_project;
use recite_core::ast::Statement;
use recite_core::schema::ProjectSchema;
use recite_import::{ImportStatus, Location, Provenance, unconverted_text};
use recite_parser::parse;
use recite_ui::UiArg;

use super::{Converted, ImportArgs, Inputs, Story, convert, summary};
use crate::diagnostics::{Subject, report_success};
use crate::error::{CliError, ImportInputError};
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

/// A line or choice in Recite source.
struct Spoken {
    place: String,
    id: Option<String>,
    speaker: Option<String>,
    /// With a line's plural after `| `.
    text: String,
}

/// A line or choice in the script.
struct Original {
    /// Its file and line.
    at: (String, u32),
    id: Option<String>,
    /// Whether the script gives it the ID. Any other ID can change until translations use it.
    is_tagged: bool,
    speaker: Option<String>,
    /// As Recite writes it. Unknown when Recite can't read it.
    text: Option<String>,
    /// As it's shown to the author.
    shown: String,
}

impl Original {
    fn place(&self) -> String {
        let (file, line) = &self.at;
        format!("{file}:{line}")
    }
}

pub(super) fn run(
    args: &ImportArgs,
    project: &Path,
    schema: Option<&ProjectSchema>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let story = Story::find(args.from, &args.inputs)?;
    if story.family.has_records() || story.family == super::Family::Articy {
        return Err(ImportInputError::CheckUnsupported.into());
    }
    let converted = convert(&story, None, schema, None)?;
    if converted.report.status == ImportStatus::Invalid {
        let Converted { report, inputs } = &converted;
        summary::review(stderr, messages, report, inputs, None)?;
        return Err(CliError::Diagnostics);
    }
    let originals = originals(&converted, schema)?;
    let mut project = Project::read(project)?;
    let mut problems = BTreeSet::new();
    let mut is_same = true;
    let mut unread: usize = 0;
    for original in &originals {
        let found = project.find(original);
        match found {
            Found::Same => continue,
            Found::Unread => unread += 1,
            Found::Missing | Found::Changed(_) | Found::OtherSpeaker(_) => is_same = false,
        }
        problems.insert((&original.at, describe(messages, original, &found)));
    }
    for (_, problem) in &problems {
        writeln!(stderr, "{problem}")?;
    }
    if !is_same {
        return Err(CliError::Diagnostics);
    }
    let count = originals.len() - unread;
    if unread > 0 {
        let rest = messages.format(MsgId::CliImportCheckRest, [("count", count)]);
        writeln!(stderr, "{rest}")?;
        return Ok(());
    }
    let same = messages.format(MsgId::CliImportCheckSame, [("count", count)]);
    report_success(stderr, messages, Subject::Message(same))
}

fn describe(messages: &Messages, original: &Original, found: &Found<'_>) -> String {
    let place = original.place();
    let nobody = messages.text(MsgId::CliStatsNoSpeaker);
    let speaker = |speaker: &Option<String>| speaker.clone().unwrap_or_else(|| nobody.clone());
    let (message, arguments) = match found {
        Found::Same => return String::new(),
        Found::Unread => (MsgId::CliImportCheckUnread, vec![("place", place)]),
        Found::Missing => match &original.id {
            Some(id) if original.is_tagged => (
                MsgId::CliImportCheckMissingId,
                vec![
                    ("place", place),
                    ("id", id.clone()),
                    ("text", original.shown.clone()),
                ],
            ),
            _ => (
                MsgId::CliImportCheckMissing,
                vec![("place", place), ("text", original.shown.clone())],
            ),
        },
        Found::Changed(spoken) => (
            MsgId::CliImportCheckChanged,
            vec![
                ("place", spoken.place.clone()),
                ("text", spoken.text.clone()),
                ("original", place),
                ("original_text", original.shown.clone()),
            ],
        ),
        Found::OtherSpeaker(spoken) => (
            MsgId::CliImportCheckSpeaker,
            vec![
                ("place", spoken.place.clone()),
                ("text", spoken.text.clone()),
                ("speaker", speaker(&spoken.speaker)),
                ("original", place),
                ("original_speaker", speaker(&original.speaker)),
            ],
        ),
    };
    let arguments = arguments.into_iter();
    messages.format(
        message,
        arguments.map(|(name, text)| (name, UiArg::from(text))),
    )
}

/// Every line and choice of the script, with the ones that Recite converted first.
fn originals(
    converted: &Converted,
    schema: Option<&ProjectSchema>,
) -> Result<Vec<Original>, CliError> {
    let Converted { report, inputs } = converted;
    let mut originals = Vec::new();
    for file in &report.files {
        let mappings = file.mappings.iter();
        let mappings = mappings
            .filter(|mapping| matches!(mapping.construct.as_str(), "line" | "choice"))
            .map(|mapping| (mapping.generated_id.as_str(), mapping))
            .collect::<BTreeMap<_, _>>();
        for spoken in spoken(&file.path, &file.source) {
            let mapping = spoken.id.as_deref().and_then(|id| mappings.get(id));
            let Some(mapping) = mapping else {
                continue;
            };
            originals.push(Original {
                at: at(inputs, &mapping.provenance),
                is_tagged: mapping.original_id.is_some(),
                id: spoken.id,
                speaker: spoken.speaker,
                shown: spoken.text.clone(),
                text: Some(spoken.text),
            });
        }
    }
    let left = unconverted_text(report, &inputs.files(), schema).map_err(CliError::Import)?;
    originals.extend(left.into_iter().map(|left| Original {
        at: at(inputs, &left.provenance),
        is_tagged: left.id.is_some(),
        id: left.id,
        speaker: left.speaker,
        shown: left.original,
        text: left.text,
    }));
    Ok(originals)
}

fn at(inputs: &Inputs, provenance: &Provenance) -> (String, u32) {
    let file = &provenance.file;
    let path = inputs
        .path_of(file)
        .map_or_else(|| file.clone(), display_path);
    match &provenance.location {
        Location::Text { span } => (path, span.start.line()),
        _ => (path, 1),
    }
}

fn spoken(path: &str, source: &str) -> Vec<Spoken> {
    let mut found = Vec::new();
    for block in parse(path, source).lower_source_file().source_file.blocks {
        block.visit_statements_depth_first(&mut |statement| {
            let (id, speaker, text, span) = match statement {
                Statement::Line(line) => {
                    let text = match &line.plural_source_text {
                        Some(plural) => format!("{}\n| {}", line.source_text.text, plural.text),
                        None => line.source_text.text.clone(),
                    };
                    let speaker = line.speaker.as_ref().or(block.default_speaker.as_ref());
                    let id = line.id.as_ref().map(ToString::to_string);
                    (id, speaker.map(ToString::to_string), text, &line.span)
                }
                Statement::Choice(choice) => {
                    let id = choice.id.as_ref().map(ToString::to_string);
                    (id, None, choice.source_text.text.clone(), &choice.span)
                }
                _ => return,
            };
            found.push(Spoken {
                place: format!("{path}:{}", span.start.line()),
                id,
                speaker,
                text,
            });
        });
    }
    found
}

enum Found<'a> {
    Same,
    Missing,
    /// The line with the same ID says something else.
    Changed(&'a Spoken),
    OtherSpeaker(&'a Spoken),
    /// Recite can't read the original.
    Unread,
}

struct Project {
    spoken: Vec<Spoken>,
    /// Which of `spoken` stand for an original already.
    is_found: Vec<bool>,
    ids: BTreeMap<String, usize>,
    /// The lines with each text, from last to first, and with each speaker as well.
    texts: BTreeMap<String, Vec<usize>>,
    said: BTreeMap<(Option<String>, String), Vec<usize>>,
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
        let mut ids = BTreeMap::new();
        let mut texts = BTreeMap::<_, Vec<_>>::new();
        let mut said = BTreeMap::<_, Vec<_>>::new();
        for (index, line) in spoken.iter().enumerate().rev() {
            if let Some(id) = &line.id {
                ids.insert(id.clone(), index);
            }
            let text = shape(&line.text);
            let speaker = line.speaker.clone();
            said.entry((speaker, text.clone())).or_default().push(index);
            texts.entry(text).or_default().push(index);
        }
        Ok(Self {
            is_found: vec![false; spoken.len()],
            spoken,
            ids,
            texts,
            said,
        })
    }

    fn find(&mut self, original: &Original) -> Found<'_> {
        let text = original.text.as_deref().map(shape);
        let with_id = original
            .id
            .as_ref()
            .and_then(|id| self.ids.get(id))
            .copied();
        let index = match with_id {
            Some(index) if !self.is_found[index] => Some(index),
            None if original.is_tagged => return Found::Missing,
            // Two lines of a script can have one ID, and an ID it doesn't have can change.
            _ => {
                let Some(text) = &text else {
                    return Found::Unread;
                };
                self.with_text(&original.speaker, text)
            }
        };
        let Some(index) = index else {
            return Found::Missing;
        };
        self.is_found[index] = true;
        let spoken = &self.spoken[index];
        match text {
            None => Found::Unread,
            Some(text) if shape(&spoken.text) != text => Found::Changed(spoken),
            Some(_) if spoken.speaker != original.speaker => Found::OtherSpeaker(spoken),
            Some(_) => Found::Same,
        }
    }

    /// The first line that says `text` and doesn't stand for an original yet, by `speaker` if they
    /// have one.
    fn with_text(&mut self, speaker: &Option<String>, text: &str) -> Option<usize> {
        let said = self.said.get_mut(&(speaker.clone(), text.to_owned()));
        for lines in said.into_iter().chain(self.texts.get_mut(text)) {
            while let Some(index) = lines.pop() {
                if !self.is_found[index] {
                    return Some(index);
                }
            }
        }
        None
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
