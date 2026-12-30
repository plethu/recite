//! Wire data for an export preview or write.

use recite_core::DiagnosticRecord;
use recite_import::ExportFamily;
use recite_protocol::conversion::{
    Conversion, Disposition, ExportResult, FileReport, InvalidProject, ProjectReport,
};
use serde::Serialize;

use crate::args::{ExportArgs, ExportTarget};
use crate::commands::export::{PreparedProject, render_script, write_command};
use crate::error::{CliError, ProjectExportError};
use crate::fs::write_staged;
use crate::i18n::Messages;
use crate::schema_inspection::machine_path;
use crate::structured::data::{
    ArtifactMetadata, ContentDiagnosticData, StructuredOutcome, SuccessData, artifact_metadata,
    diagnostic_records,
};

#[derive(Serialize)]
pub(in crate::structured) struct ScriptResult {
    target: ExportTarget,
    diagnostics: Vec<DiagnosticRecord>,
    #[serde(flatten)]
    disposition: ScriptDisposition,
}

#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum ScriptDisposition {
    Rendered { markdown: String },
    Written { artifact: ArtifactMetadata },
}

pub(super) fn run(args: &ExportArgs, messages: &Messages) -> Result<StructuredOutcome, CliError> {
    let target = args.to.ok_or(ProjectExportError::MissingTarget)?;
    match target.family() {
        Some(family) => project(args, target, family),
        None => script(args, target, messages),
    }
}

fn project(
    args: &ExportArgs,
    target: ExportTarget,
    family: ExportFamily,
) -> Result<StructuredOutcome, CliError> {
    let mut diagnostics = Vec::new();
    let project = match PreparedProject::prepare(args, family, |found| {
        diagnostics.extend(diagnostic_records(found)?);
        Ok(())
    }) {
        Ok(project) => project,
        Err(CliError::Diagnostics) => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::ExportInvalid(InvalidProject { diagnostics }),
            ));
        }
        Err(error) => return Err(error),
    };
    let output = project.output(args, target);
    let partial = project.partial();
    let disposition = match args.output {
        None => Disposition::Previewed {
            suggested_output: machine_path(&output),
            write_command: write_command(args, target, &output, partial),
        },
        Some(_) if partial && !args.accept_partial => Disposition::AwaitingAcceptance {
            suggested_output: machine_path(&output),
            write_command: write_command(args, target, &output, partial),
        },
        Some(_) => {
            project.write(&output)?;
            Disposition::Written {
                project: machine_path(&output),
            }
        }
    };
    let game_files = project.game_files().map(|file| file.path.clone()).collect();
    let result = ExportResult {
        target: family,
        source_root: machine_path(&project.root),
        diagnostics,
        report: ProjectReport {
            format_version: ProjectReport::FORMAT_VERSION,
            content_digest: content_digest(&project),
            game_files,
            files: project
                .report
                .files
                .into_iter()
                .map(|file| FileReport {
                    path: file.path,
                    origins: file.origins,
                })
                .collect(),
            starts: project.report.starts,
            items: project.report.items,
        },
        disposition,
    };
    Ok(StructuredOutcome::Conversion(Conversion::Export(Box::new(
        result,
    ))))
}

// File counts and origins stay the same when an author edits only the dialogue.
fn content_digest(project: &PreparedProject) -> String {
    let mut digest = blake3::Hasher::new();
    for (path, contents) in project.outputs() {
        for bytes in [path.as_bytes(), contents] {
            digest.update(&(bytes.len() as u64).to_le_bytes());
            digest.update(bytes);
        }
    }
    digest.finalize().to_hex().to_string()
}

fn script(
    args: &ExportArgs,
    target: ExportTarget,
    messages: &Messages,
) -> Result<StructuredOutcome, CliError> {
    let mut diagnostics = Vec::new();
    let contents = match render_script(args, messages, |found| {
        diagnostics.extend(diagnostic_records(found)?);
        Ok(())
    }) {
        Ok(contents) => contents,
        Err(CliError::Diagnostics) => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::ExportInvalid(InvalidProject { diagnostics }),
            ));
        }
        Err(error) => return Err(error),
    };
    let disposition = match &args.output {
        Some(output) => {
            write_staged(output, &contents)?;
            ScriptDisposition::Written {
                artifact: artifact_metadata(output)?,
            }
        }
        None => ScriptDisposition::Rendered { markdown: contents },
    };
    Ok(StructuredOutcome::success(SuccessData::ScriptExport(
        ScriptResult {
            target,
            diagnostics,
            disposition,
        },
    )))
}
