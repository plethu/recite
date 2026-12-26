//! `recite export` to another tool: previews what carries over until `--output` names a new folder
//! to write the project into.

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use recite_import::{
    DEFAULT_LANGUAGE, ExportCatalog, ExportFamily, ExportReport, ExportRequest, ExportSource,
    OriginalNames,
};
use recite_ui::UiArg;

use super::game::{self, ExportGame, GameCode, Runtime};
use crate::args::{ExportArgs, ExportFormat};
use crate::commands::project_files::ProjectFiles;
use crate::diagnostics::{Subject, report_records, report_success};
use crate::error::{CliError, ProjectExportError};
use crate::fs::{display_path, write_new};
use crate::i18n::{Messages, MsgId};
use crate::migration::Prompt;
use crate::shell;

/// The formats of the tools that call the game.
pub(super) const GAME_FORMATS: &str = "ink or yarn";

pub(super) fn run(
    args: &ExportArgs,
    family: ExportFamily,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    refuse_script_options(args)?;
    let runtime = args.game.map(|game| runtime(game, family)).transpose()?;
    let files = ProjectFiles::load(&args.selection.project_root, &[], stderr, messages)?;
    files.compile("export.recitec", stderr, messages)?;
    let name = project_name(&files);
    let report = convert(&files, family, &name)?;
    let code = match (runtime, &files.schema) {
        (Some(runtime), Some(schema)) => game::code(runtime, schema, &report)?,
        _ => None,
    };
    review(stderr, messages, &files.root, &report)?;

    let partial = !report.items.is_empty();
    let Some(output) = &args.output else {
        let output = suggested_output(&name, args.format);
        return not_written(stderr, messages, args, &output, partial);
    };
    if partial && !args.accept_partial && !confirmed(&report, stderr, messages)? {
        not_written(stderr, messages, args, output, true)?;
        return Err(CliError::Diagnostics);
    }
    write(output, &report, code.as_ref())?;
    let created = messages.format(MsgId::CliProjectCreated, [("path", display_path(output))]);
    report_success(stderr, messages, Subject::Message(created))?;
    if runtime.is_some() {
        describe_code(stderr, messages, output, &files, code.as_ref())?;
    }
    Ok(())
}

/// What plays `family`'s dialogue in the game.
fn runtime(game: ExportGame, family: ExportFamily) -> Result<Runtime, ProjectExportError> {
    let (option, format) = match (game, family) {
        (ExportGame::Unity, ExportFamily::Ink) => return Ok(Runtime::Ink),
        (ExportGame::Unity, ExportFamily::Yarn) => return Ok(Runtime::YarnSpinner),
        (ExportGame::TypeScript, ExportFamily::Ink) => return Ok(Runtime::Inkjs),
        (ExportGame::TypeScript, ExportFamily::Yarn) => ("--game typescript", "ink"),
        (ExportGame::Unity | ExportGame::TypeScript, _) => ("--game", GAME_FORMATS),
    };
    Err(ProjectExportError::Option { option, format })
}

fn describe_code(
    stderr: &mut dyn Write,
    messages: &Messages,
    output: &Path,
    files: &ProjectFiles,
    code: Option<&GameCode>,
) -> Result<(), CliError> {
    let Some(code) = code else {
        let reason = match files.schema {
            Some(_) => MsgId::CliImportNoGameCode,
            None => MsgId::CliImportNoGameSchema,
        };
        writeln!(stderr, "{}", messages.text(reason))?;
        return Ok(());
    };
    let path = display_path(&output.join(&code.bindings.path));
    let line = messages.format(MsgId::CliImportGameCode, [("path", path)]);
    writeln!(stderr, "{line}")?;
    if let Some(folder) = code
        .handlers
        .first()
        .and_then(|file| Path::new(&file.path).parent())
    {
        let line = messages.format(
            MsgId::CliExportGameHandlers,
            [
                ("count", UiArg::from(code.handlers.len())),
                ("path", UiArg::from(display_path(&output.join(folder)))),
            ],
        );
        writeln!(stderr, "{line}")?;
    }
    Ok(())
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
            format: "script",
        }
        .into()),
        None => Ok(()),
    }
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

/// What changed or was left out, what each source becomes, and where its scenes start.
fn review(
    stderr: &mut dyn Write,
    messages: &Messages,
    root: &Path,
    report: &ExportReport,
) -> Result<(), CliError> {
    let records = report
        .items
        .iter()
        .map(|item| {
            let mut record = item.diagnostic.clone();
            record.span.file = root.join(&record.span.file).to_string_lossy().into_owned();
            record
        })
        .collect::<Vec<_>>();
    if !records.is_empty() {
        report_records(stderr, messages, &records)?;
    }
    let origins = report
        .files
        .iter()
        .flat_map(|file| file.origins.iter().map(move |origin| (file, origin)));
    for (file, origin) in origins {
        let line = messages.format(
            MsgId::CliImportFile,
            [
                ("input", UiArg::from(origin.path.clone())),
                ("output", UiArg::from(file.path.clone())),
                ("blocks", UiArg::from(origin.blocks)),
                ("lines", UiArg::from(origin.lines)),
                ("choices", UiArg::from(origin.choices)),
            ],
        );
        writeln!(stderr, "{line}")?;
    }
    if !report.starts.is_empty() {
        let starts = messages.format(
            MsgId::CliExportStarts,
            [("starts", report.starts.join(", "))],
        );
        writeln!(stderr, "{starts}")?;
    }
    Ok(())
}

/// Asks whether to write a project that differs, when there's someone to ask.
fn confirmed(
    report: &ExportReport,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<bool, CliError> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Ok(false);
    }
    let question = messages.format(
        MsgId::CliImportGuideWritePartial,
        [("count", report.items.len())],
    );
    let mut stdin = io::stdin().lock();
    let answer = Prompt::new(&mut stdin, stderr, messages).confirm(&question, true)?;
    Ok(answer == Some(true))
}

fn write(output: &Path, report: &ExportReport, code: Option<&GameCode>) -> Result<(), CliError> {
    // create_dir is exclusive, so an existing folder, file or symlink is never written into.
    fs::create_dir(output).map_err(|source| CliError::Write {
        path: output.to_owned(),
        source,
    })?;
    for file in &report.files {
        write_new(&output.join(&file.path), file.contents.as_bytes())?;
    }
    let code = code
        .into_iter()
        .flat_map(|code| code.handlers.iter().chain([&code.bindings]));
    for file in code {
        write_new(&output.join(&file.path), file.contents.as_bytes())?;
    }
    Ok(())
}

/// Says nothing was written and gives the command that writes the project to `output`.
fn not_written(
    stderr: &mut dyn Write,
    messages: &Messages,
    args: &ExportArgs,
    output: &Path,
    partial: bool,
) -> Result<(), CliError> {
    let id = if partial {
        MsgId::CliImportPreviewPartial
    } else {
        MsgId::CliImportPreview
    };
    writeln!(stderr, "{}", messages.text(id))?;
    let mut words = vec!["recite export".to_owned()];
    let root = &args.selection.project_root;
    if root != Path::new(".") {
        words.push(shell::word(&display_path(root)));
    }
    words.push(format!("--format {}", format_name(args.format)));
    if let Some(game) = args.game.and_then(|game| game.to_possible_value()) {
        words.push(format!("--game {}", game.get_name()));
    }
    if partial {
        words.push("--accept-partial".to_owned());
    }
    words.push(format!("--output {}", shell::word(&display_path(output))));
    writeln!(stderr, "  {}", words.join(" "))?;
    Ok(())
}

fn format_name(format: ExportFormat) -> String {
    format
        .to_possible_value()
        .map_or_else(String::new, |value| value.get_name().to_owned())
}

/// A folder that doesn't exist yet in the working directory, named after the project and the tool.
fn suggested_output(name: &str, format: ExportFormat) -> PathBuf {
    let base = format!("{name}-{}", format_name(format));
    std::iter::once(base.clone())
        .chain((2..).map(|number| format!("{base}-{number}")))
        .map(PathBuf::from)
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| PathBuf::from(base))
}
