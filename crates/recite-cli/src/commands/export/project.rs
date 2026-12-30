//! `recite export` to another tool: previews what carries over until `--output` names a new folder
//! to write the project into.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use recite_config::discover_project;
use recite_core::{Diagnostic, project::validate_project_scene_references};
use recite_import::{
    DEFAULT_LANGUAGE, ExportCatalog, ExportFamily, ExportReport, ExportRequest, ExportSource,
    OriginalNames,
};

use super::game::{self, ExportGame, GameCode, Runtime};
use crate::args::{ExportArgs, ExportTarget};
use crate::commands::project_files::ProjectFiles;
use crate::diagnostics::{Subject, report_diagnostics, report_success};
use crate::error::{CliError, ProjectExportError};
use crate::fs::{display_path, write_new};
use crate::game_code::WrittenGameCode;
use crate::i18n::{Messages, MsgId};
use crate::migration::Prompt;

/// The formats of the tools that call the game.
pub(super) const GAME_TARGETS: &str = "ink or yarn";

mod review;
pub(crate) use review::write_command;
#[cfg(test)]
mod tests;

pub(crate) struct PreparedProject {
    pub(crate) root: PathBuf,
    pub(crate) report: ExportReport,
    name: String,
    code: Option<GameCode>,
    has_schema: bool,
}

impl PreparedProject {
    pub(crate) fn prepare(
        args: &ExportArgs,
        family: ExportFamily,
        diagnostics: impl FnMut(&[Diagnostic]) -> Result<(), CliError>,
    ) -> Result<Self, CliError> {
        refuse_script_options(args)?;
        let runtime = args.game.map(|game| runtime(game, family)).transpose()?;
        let files = load_validated_files(&args.selection.project_root, diagnostics)?;
        let name = project_name(&files);
        let report = convert(&files, family, &name)?;
        let code = match (runtime, &files.schema) {
            (Some(runtime), Some(schema)) => game::code(runtime, schema, &report)?,
            _ => None,
        };
        Ok(Self {
            root: files.root,
            has_schema: files.schema.is_some(),
            name,
            report,
            code,
        })
    }

    pub(crate) fn partial(&self) -> bool {
        !self.report.items.is_empty()
    }

    pub(crate) fn output(&self, args: &ExportArgs, target: ExportTarget) -> PathBuf {
        args.output
            .clone()
            .unwrap_or_else(|| suggested_output(&self.name, target))
    }

    pub(crate) fn game_files(&self) -> impl Iterator<Item = &crate::game_code::GameFile> {
        self.code
            .iter()
            .flat_map(|code| code.handlers.iter().chain([&code.bindings]))
    }

    pub(crate) fn outputs(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.report
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.contents.as_bytes()))
            .chain(
                self.game_files()
                    .map(|file| (file.path.as_str(), file.contents.as_bytes())),
            )
    }

    pub(crate) fn write(&self, output: &Path) -> Result<(), CliError> {
        // Reserve the destination before writing any files, including if it is a symlink.
        fs::create_dir(output).map_err(|source| CliError::Write {
            path: output.to_owned(),
            source,
        })?;
        for (path, contents) in self.outputs() {
            write_new(&output.join(path), contents)?;
        }
        Ok(())
    }
}

pub(super) fn run(
    args: &ExportArgs,
    target: ExportTarget,
    family: ExportFamily,
    input: Option<&mut dyn BufRead>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = PreparedProject::prepare(args, family, |diagnostics| {
        report_diagnostics(stderr, messages, diagnostics.iter()).map(|_| ())
    })?;
    review::show(stderr, messages, &project)?;

    let mut output = project.output(args, target);
    let guided = args.to.is_none() && args.output.is_none();
    let mut prompt = input.map(|input| Prompt::new(input, stderr, messages));
    if args.output.is_none() && !guided {
        return review::not_written(stderr, messages, args, target, &output, project.partial());
    }
    if project.partial() && !args.accept_partial {
        let question = messages.format(
            MsgId::CliImportGuideWritePartial,
            [("count", project.report.items.len())],
        );
        let accepted = match &mut prompt {
            Some(prompt) => prompt.confirm(&question, false)? == Some(true),
            None => false,
        };
        if !accepted {
            review::not_written(stderr, messages, args, target, &output, true)?;
            return if guided {
                Ok(())
            } else {
                Err(CliError::Diagnostics)
            };
        }
    }
    if guided {
        let Some(mut prompt) = prompt else {
            return Err(ProjectExportError::MissingTarget.into());
        };
        let Some(folder) = prompt.new_folder(&output)? else {
            return review::not_written(stderr, messages, args, target, &output, project.partial());
        };
        output = folder;
    }
    project.write(&output)?;
    let created = messages.format(MsgId::CliProjectCreated, [("path", display_path(&output))]);
    report_success(stderr, messages, Subject::Message(created))?;
    if args.game.is_some() {
        describe_code(stderr, messages, &output, &project)?;
    }
    Ok(())
}

/// What plays `family`'s dialogue in the game.
fn runtime(game: ExportGame, family: ExportFamily) -> Result<Runtime, ProjectExportError> {
    let (option, target) = match (game, family) {
        (ExportGame::Unity, ExportFamily::Ink) => return Ok(Runtime::Ink),
        (ExportGame::Unity, ExportFamily::Yarn) => return Ok(Runtime::YarnSpinner),
        (ExportGame::TypeScript, ExportFamily::Ink) => return Ok(Runtime::Inkjs),
        (ExportGame::TypeScript, ExportFamily::Yarn) => ("--game typescript", "ink"),
        (ExportGame::Unity | ExportGame::TypeScript, _) => ("--game", GAME_TARGETS),
    };
    Err(ProjectExportError::Option { option, target })
}

fn describe_code(
    stderr: &mut dyn Write,
    messages: &Messages,
    output: &Path,
    project: &PreparedProject,
) -> Result<(), CliError> {
    let Some(code) = &project.code else {
        let reason = if project.has_schema {
            MsgId::CliImportNoGameCode
        } else {
            MsgId::CliImportNoGameSchema
        };
        writeln!(stderr, "{}", messages.text(reason))?;
        return Ok(());
    };
    let handlers = code.handlers.first();
    let folder = handlers.and_then(|file| Path::new(&file.path).parent());
    let written = WrittenGameCode {
        path: &output.join(&code.bindings.path),
        handlers: &output.join(folder.unwrap_or(Path::new(""))),
        unfinished_handlers: code.handlers.len(),
    };
    written.describe(stderr, messages)
}

fn refuse_script_options(args: &ExportArgs) -> Result<(), CliError> {
    let selection = &args.selection;
    let given = [
        (selection.locale.is_some(), "--locale"),
        (!selection.scenes.is_empty(), "--scene"),
        (!selection.blocks.is_empty(), "--block"),
    ];
    match given.into_iter().find(|(given, _)| *given) {
        Some((_, option)) => Err(ProjectExportError::Option {
            option,
            target: "script",
        }
        .into()),
        None => Ok(()),
    }
}

fn load_validated_files(
    root: &Path,
    mut diagnostics: impl FnMut(&[Diagnostic]) -> Result<(), CliError>,
) -> Result<ProjectFiles, CliError> {
    let (files, manifest) = {
        let discovery =
            discover_project(root).map_err(|source| CliError::ProjectDiscovery { source })?;
        let files = ProjectFiles::from_report_reporting(&discovery, &[], &mut diagnostics)?;
        (files, discovery.manifest().source().clone())
    };
    let dialogue = files.compile_reporting("export.recitec", &mut diagnostics)?;
    let scene_errors =
        validate_project_scene_references(&manifest, &dialogue, files.schema.as_ref());
    if !scene_errors.is_empty() {
        diagnostics(&scene_errors)?;
        return Err(CliError::Diagnostics);
    }
    Ok(files)
}

fn convert(
    files: &ProjectFiles,
    family: ExportFamily,
    name: &str,
) -> Result<ExportReport, CliError> {
    let sources = files
        .documents
        .iter()
        .map(|(path, source)| ExportSource::new(path, source))
        .collect::<Vec<_>>();

    let catalogs = files
        .catalogs
        .iter()
        .map(|catalog| ExportCatalog::new(&catalog.display, &catalog.document))
        .collect::<Vec<_>>();
    let originals = original_names(&files.root)?;
    let mut request = ExportRequest::new(family, name, &sources);
    request.schema = files.schema.as_ref();
    request.originals = originals.as_ref();
    request.language = files.source_language.as_deref().unwrap_or(DEFAULT_LANGUAGE);
    request.scenes = &files.scenes;
    request.catalogs = &catalogs;
    recite_import::export(&request).map_err(|error| ProjectExportError::Convert(error).into())
}

fn original_names(root: &Path) -> Result<Option<OriginalNames>, CliError> {
    let path = root.join(OriginalNames::FILE_NAME);
    match recite_core::read_text(&path) {
        Ok(text) => OriginalNames::parse(&text)
            .map(Some)
            .map_err(|source| ProjectExportError::OriginalNames { path, source }.into()),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(CliError::Read { path, source }),
    }
}

fn project_name(files: &ProjectFiles) -> String {
    files.root.file_name().map_or_else(
        || "dialogue".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A folder that doesn't exist yet in the working directory, named after the project and the tool.
fn suggested_output(name: &str, target: ExportTarget) -> PathBuf {
    let base = format!("{name}-{}", target.name());
    std::iter::once(base.clone())
        .chain((2..).map(|number| format!("{base}-{number}")))
        .map(PathBuf::from)
        .find(|candidate| !candidate.exists() && !candidate.is_symlink())
        .unwrap_or_else(|| PathBuf::from(base))
}
