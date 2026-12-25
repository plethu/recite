//! The guided import: `recite import` without inputs, in a terminal. It finds the stories in the
//! folder, asks only what it can't work out, previews the result and writes the project, so
//! nobody needs to know the flags to bring a story in.
use std::path::{Path, PathBuf};

use recite_import::{FieldMapping, ImportStatus};

use super::discover::{Found, Group, Kind, classify, discover};
use super::prompt::Prompt;
use super::{Family, Game, convert, project, suggested_output, summary};
use crate::error::CliError;
use crate::fs::{display_path, load_optional_schema, write_new};
use crate::i18n::MsgId;

mod columns;

/// What the questions settled, ready to import.
struct Plan {
    family: Family,
    /// The file the story starts in comes first.
    inputs: Vec<PathBuf>,
    mapping: Option<FieldMapping>,
    /// The file `mapping` was read from, when it wasn't chosen column by column.
    mapping_file: Option<PathBuf>,
    schema: Option<PathBuf>,
    game: Option<Game>,
}

impl Plan {
    /// Says nothing was written, with the command that writes the project later. Columns chosen
    /// here have no file for that command to name, so the writer is offered one first.
    fn not_written(&mut self, prompt: &mut Prompt<'_>, partial: bool) -> Result<(), CliError> {
        if let Some(mapping) = &self.mapping
            && self.mapping_file.is_none()
        {
            let path = mapping_path(&self.inputs[0]);
            let question = prompt.messages.format(
                MsgId::CliImportGuideSaveMapping,
                [("path", display_path(&path))],
            );
            if prompt.confirm(&question, true)? != Some(true) {
                return nothing_written(prompt);
            }
            let json = serde_json::to_string_pretty(mapping).map_err(CliError::ImportJson)?;
            write_new(&path, format!("{json}\n").as_bytes())?;
            self.mapping_file = Some(path);
        }
        let rerun = summary::Rerun {
            inputs: &self.inputs,
            from: None,
            mapping: self.mapping_file.as_deref(),
            schema: self.schema.as_deref(),
            game: self.game,
        };
        let output = suggested_output(&self.inputs);
        summary::not_written(prompt.output, prompt.messages, &rerun, &output, partial)
    }
}

pub(super) fn run(prompt: &mut Prompt<'_>, folder: &Path) -> Result<(), CliError> {
    prompt.say(&prompt.messages.text(MsgId::CliImportGuideIntro))?;
    let Some(mut plan) = plan(prompt, folder)? else {
        return nothing_written(prompt);
    };
    let schema = load_optional_schema(plan.schema.as_deref(), prompt.output, prompt.messages)?;
    let import = |plan: &Plan| {
        convert(
            &plan.inputs,
            plan.family,
            plan.mapping.as_ref(),
            schema.as_ref(),
            plan.game,
        )
    };
    let mut converted = import(&plan)?;
    if project::needs_game_code(&converted.report, schema.as_ref())? {
        let Some(game) = choose_game(prompt)? else {
            return nothing_written(prompt);
        };
        plan.game = game;
        converted = import(&plan)?;
    }
    let report = &converted.report;
    prompt.say("")?;
    summary::review(
        prompt.output,
        prompt.messages,
        report,
        &converted.inputs,
        None,
    )?;
    let block = match (&report.default_block, report.status) {
        (None, _) | (_, ImportStatus::Invalid) => {
            summary::invalid(prompt.output, prompt.messages)?;
            return Err(CliError::Diagnostics);
        }
        (Some(block), _) => block,
    };
    let partial = report.status == ImportStatus::Partial;
    if partial {
        let question = prompt.messages.format(
            MsgId::CliImportGuideWritePartial,
            [("count", summary::review_count(report))],
        );
        match prompt.confirm(&question, true)? {
            Some(true) => {}
            Some(false) => return plan.not_written(prompt, partial),
            None => return nothing_written(prompt),
        }
    }
    let Some(root) = ask_folder(prompt, &plan.inputs)? else {
        return plan.not_written(prompt, partial);
    };
    let schema = plan.schema.as_deref().zip(schema.as_ref());
    let written = project::write(&root, report, &converted.inputs, block, schema, plan.game)?;
    summary::created(prompt.output, prompt.messages, &written)
}

fn plan(prompt: &mut Prompt<'_>, folder: &Path) -> Result<Option<Plan>, CliError> {
    let Some(found) = find(prompt, folder)? else {
        return Ok(None);
    };
    let Some(group) = choose_group(prompt, found.stories)? else {
        return Ok(None);
    };
    let family = group.family;
    let is_project = group.is_project;
    let Some(inputs) = choose_files(prompt, group)? else {
        return Ok(None);
    };
    let (mapping, mapping_file) = if family.has_records() && !is_project {
        match columns::choose(prompt, family, &inputs[0], &found.mappings)? {
            Some((mapping, file)) => (Some(mapping), file),
            None => return Ok(None),
        }
    } else {
        (None, None)
    };
    // A project brings the schema it needs.
    let schemas = if is_project {
        &[]
    } else {
        found.schemas.as_slice()
    };
    let Some(schema) = choose_schema(prompt, schemas)? else {
        return Ok(None);
    };
    Ok(Some(Plan {
        family,
        inputs,
        mapping,
        mapping_file,
        schema,
        game: None,
    }))
}

/// The stories under `folder`, or wherever the writer points when there are none.
fn find(prompt: &mut Prompt<'_>, folder: &Path) -> Result<Option<Found>, CliError> {
    let mut found = discover(folder)?;
    if found.stories.is_empty() {
        prompt.section(&prompt.messages.text(MsgId::CliImportGuideNoneHere))?;
    }
    while found.stories.is_empty() {
        let question = prompt.messages.text(MsgId::CliImportGuideWhere);
        let Some(answer) = prompt.text(&question, None)? else {
            return Ok(None);
        };
        let path = PathBuf::from(answer);
        let shown = display_path(&path);
        if path.is_dir() {
            found = discover(&path)?;
            if found.stories.is_empty() {
                let none = prompt
                    .messages
                    .format(MsgId::CliImportGuideNoneIn, [("folder", shown)]);
                prompt.retry(&none)?;
            }
        } else if !path.is_file() {
            let missing = prompt
                .messages
                .format(MsgId::CliImportGuideMissing, [("path", shown)]);
            prompt.retry(&missing)?;
        } else {
            match classify(&path) {
                Some(Kind::Story(family)) => found.stories.push(Group {
                    family,
                    files: vec![path],
                    is_project: false,
                }),
                Some(Kind::Project) => found.stories.push(Group::project(path)),
                Some(Kind::Schema | Kind::Mapping) | None => {
                    let unreadable = prompt
                        .messages
                        .format(MsgId::CliImportGuideNotStory, [("path", shown)]);
                    prompt.retry(&unreadable)?;
                }
            }
        }
    }
    Ok(Some(found))
}

fn choose_group(
    prompt: &mut Prompt<'_>,
    mut groups: Vec<Group>,
) -> Result<Option<Group>, CliError> {
    if groups.len() > 1 {
        prompt.section(&prompt.messages.text(MsgId::CliImportGuideFoundTools))?;
        let options = groups
            .iter()
            .map(|group| {
                if let ([file], true) = (group.files.as_slice(), group.is_project) {
                    return display_path(file);
                }
                prompt.messages.format(
                    MsgId::CliImportGuideToolOption,
                    [
                        ("tool", recite_ui::UiArg::from(group.family.tool())),
                        ("count", recite_ui::UiArg::from(group.files.len())),
                    ],
                )
            })
            .collect::<Vec<_>>();
        prompt.list(&options)?;
        let question = prompt.messages.text(MsgId::CliImportGuideWhichTool);
        let Some(index) = prompt.choose(&question, &options, 0)? else {
            return Ok(None);
        };
        return Ok(Some(groups.swap_remove(index)));
    }
    Ok(groups.pop())
}

/// The files to import, with the one the story starts in first.
fn choose_files(prompt: &mut Prompt<'_>, group: Group) -> Result<Option<Vec<PathBuf>>, CliError> {
    let family = group.family;
    let tool = if group.is_project {
        "Recite"
    } else {
        family.tool()
    };
    let mut files = group.files;
    if let [file] = files.as_slice() {
        let found = prompt.messages.format(
            MsgId::CliImportGuideFoundOne,
            [("path", display_path(file)), ("tool", tool.to_owned())],
        );
        prompt.section(&found)?;
        return Ok(Some(files));
    }
    let found = prompt.messages.format(
        MsgId::CliImportGuideFoundMany,
        [
            ("count", recite_ui::UiArg::from(files.len())),
            ("tool", recite_ui::UiArg::from(tool)),
        ],
    );
    prompt.section(&found)?;
    prompt.list(&shown_paths(&files))?;
    let question = prompt.messages.text(MsgId::CliImportGuideAll);
    match prompt.confirm(&question, true)? {
        None => return Ok(None),
        Some(true) => {}
        Some(false) => {
            let question = prompt.messages.text(MsgId::CliImportGuideWhichFiles);
            let Some(chosen) = prompt.choose_many(&question, files.len())? else {
                return Ok(None);
            };
            files = chosen
                .into_iter()
                .map(|index| files[index].clone())
                .collect();
            if files.len() > 1 {
                prompt.list(&shown_paths(&files))?;
            }
        }
    }
    if files.len() > 1 {
        let question = prompt.messages.text(MsgId::CliImportGuideStart);
        let likely = likely_start(&files, family);
        let Some(start) = prompt.choose(&question, &shown_paths(&files), likely)? else {
            return Ok(None);
        };
        let first = files.remove(start);
        files.insert(0, first);
    }
    Ok(Some(files))
}

/// The file that defines a block called `Start`, the name Yarn Spinner and Twine give the opening
/// by default, or the first file. Records need their mapping to be read, so they keep the first.
fn likely_start(files: &[PathBuf], family: Family) -> usize {
    if family.has_records() {
        return 0;
    }
    convert(files, family, None, None, None)
        .ok()
        .and_then(|converted| {
            let start = converted.report.files.iter().find(|file| {
                file.block_names()
                    .any(|name| name.eq_ignore_ascii_case("start"))
            })?;
            files.iter().position(|path| path.ends_with(&start.file))
        })
        .unwrap_or_default()
}

/// `Some(None)` when no schema is used, and `None` when input ended.
fn choose_schema(
    prompt: &mut Prompt<'_>,
    schemas: &[PathBuf],
) -> Result<Option<Option<PathBuf>>, CliError> {
    match schemas {
        [] => Ok(Some(None)),
        [schema] => {
            let question = prompt.messages.format(
                MsgId::CliImportGuideSchema,
                [("path", display_path(schema))],
            );
            Ok(prompt
                .confirm(&question, true)?
                .map(|check| check.then(|| schema.clone())))
        }
        _ => {
            let options = shown_paths(schemas);
            prompt.list_or_none(&options)?;
            let question = prompt.messages.text(MsgId::CliImportGuideWhichSchema);
            Ok(prompt
                .choose_or_none(&question, &options, Some(0))?
                .map(|chosen| chosen.map(|index| schemas[index].clone())))
        }
    }
}

/// `Some(None)` when no game code is wanted, and `None` when input ended.
fn choose_game(prompt: &mut Prompt<'_>) -> Result<Option<Option<Game>>, CliError> {
    prompt.section(&prompt.messages.text(MsgId::CliImportGuideGame))?;
    let options = Game::ALL.map(|game| game.tool().to_owned());
    prompt.list_or_none(&options)?;
    let question = prompt.messages.text(MsgId::CliImportGuideWhichGame);
    let chosen = prompt.choose_or_none(&question, &options, None)?;
    Ok(chosen.map(|chosen| chosen.map(|index| Game::ALL[index])))
}

/// A folder for the project that doesn't exist yet.
fn ask_folder(prompt: &mut Prompt<'_>, inputs: &[PathBuf]) -> Result<Option<PathBuf>, CliError> {
    let question = prompt.messages.text(MsgId::CliImportGuideFolder);
    loop {
        let suggested = display_path(&suggested_output(inputs));
        let Some(answer) = prompt.text(&question, Some(&suggested))? else {
            return Ok(None);
        };
        let root = PathBuf::from(answer);
        if !root.exists() {
            return Ok(Some(root));
        }
        let exists = prompt.messages.format(
            MsgId::CliImportGuideFolderExists,
            [("path", display_path(&root))],
        );
        prompt.retry(&exists)?;
    }
}

/// A file beside the records for their columns, named after them, that doesn't exist yet.
fn mapping_path(records: &Path) -> PathBuf {
    let stem = records
        .file_stem()
        .map_or_else(|| "records".into(), |stem| stem.to_string_lossy());
    std::iter::once(format!("{stem}.mapping.json"))
        .chain((2..).map(|number| format!("{stem}.mapping-{number}.json")))
        .map(|name| records.with_file_name(name))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| records.with_extension("mapping.json"))
}

fn shown_paths(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| display_path(path)).collect()
}

fn nothing_written(prompt: &mut Prompt<'_>) -> Result<(), CliError> {
    prompt.say(&prompt.messages.text(MsgId::CliImportGuideNothingWritten))
}

#[cfg(test)]
mod tests;
