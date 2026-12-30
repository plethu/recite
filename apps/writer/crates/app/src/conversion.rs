//! Preview and publish new projects using the CLI's structured conversion contract.
mod executable;
mod report;
#[cfg(test)]
mod tests;

pub(crate) use executable::Cli;
use recite_config::publication::{destination, publish};
pub use recite_protocol::conversion::Readiness;
use recite_protocol::{
    ErrorCode, MachinePathProjection, Response, StructuredCommand, StructuredInvocation,
    conversion::Conversion,
};
use report::incompatible;
pub use report::{Finding, Outcome, Review};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};
use tokio::{process::Command, sync::oneshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Import,
    Export,
}
impl Direction {
    fn command(self) -> StructuredCommand {
        match self {
            Self::Import => StructuredCommand::Import,
            Self::Export => StructuredCommand::Export,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Ink,
    Yarn,
    Twee,
    Json,
    Csv,
    Articy,
}
impl Format {
    pub const PROJECT: [Self; 4] = [Self::Ink, Self::Yarn, Self::Twee, Self::Json];
    pub const IMPORT: [Self; 6] = [
        Self::Ink,
        Self::Yarn,
        Self::Twee,
        Self::Json,
        Self::Csv,
        Self::Articy,
    ];

    pub const fn accepts_mapping(self) -> bool {
        matches!(self, Self::Json | Self::Csv)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Ink => "Ink",
            Self::Yarn => "Yarn Spinner",
            Self::Twee => "Twine (Twee)",
            Self::Json => "JSON",
            Self::Csv => "CSV",
            Self::Articy => "articy:draft X",
        }
    }

    fn wire(self) -> &'static str {
        match self {
            Self::Ink => "ink",
            Self::Yarn => "yarn",
            Self::Twee => "twee",
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Articy => "articy",
        }
    }
}

pub struct Source {
    pub(crate) cli: Cli,
    pub direction: Direction,
    pub path: PathBuf,
    pub mapping: Option<PathBuf>,
}

pub enum Operation {
    Preview(Option<Format>),
    Write { output: PathBuf, approval: Approval },
}

pub struct Approval {
    data: Arc<Conversion>,
    format: Format,
    partial: bool,
}
impl Approval {
    pub(crate) fn format(&self) -> Format {
        self.format
    }
}
impl Review {
    pub(crate) fn approval(&self) -> Option<Approval> {
        (self.outcome != Outcome::Invalid).then(|| Approval {
            data: self.data.clone(),
            format: self.format,
            partial: self.outcome == Outcome::Partial,
        })
    }
}

pub enum Finished {
    Review(Review),
    Changed(Review),
    Written(PathBuf),
    Cancelled,
}

pub struct Job {
    pub source: Source,
    pub operation: Operation,
    pub cancel: oneshot::Receiver<()>,
}
impl Job {
    pub async fn run(self) -> Result<Finished, String> {
        let Self {
            source,
            operation,
            mut cancel,
        } = self;
        match operation {
            Operation::Preview(format) => tokio::select! {
                biased;
                _ = &mut cancel => Ok(Finished::Cancelled),
                reviewed = run_cli(&source, format, None, false) => reviewed.map(Finished::Review),
            },
            Operation::Write { output, approval } => {
                write(&source, &output, &approval, &mut cancel).await
            }
        }
    }
}

async fn write(
    source: &Source,
    output: &Path,
    approval: &Approval,
    cancel: &mut oneshot::Receiver<()>,
) -> Result<Finished, String> {
    let latest = tokio::select! {
        biased;
        _ = &mut *cancel => return Ok(Finished::Cancelled),
        result = run_cli(source, Some(approval.format), None, false) => result?,
    };
    if !same_report(&approval.data, &latest.data) || latest.outcome == Outcome::Invalid {
        return Ok(Finished::Changed(latest));
    }
    let destination = destination(&source.path, output)?;
    let parent = destination.parent().ok_or("Choose a parent folder.")?;
    let workspace = tempfile::Builder::new()
        .prefix(".recite-conversion-")
        .tempdir_in(parent)
        .map_err(|error| format!("Cannot prepare the destination. {error}"))?;
    let staged = workspace.path().join("project");
    let stage = Stage {
        path: &staged,
        destination: &destination,
    };
    let result = tokio::select! {
        biased;
        _ = &mut *cancel => return Ok(Finished::Cancelled),
        result = run_cli(source, Some(approval.format), Some(stage), approval.partial) => result,
    };
    if !matches!(cancel.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
        return Ok(Finished::Cancelled);
    }
    publication(result, approval, &staged, &destination)
}

struct Stage<'a> {
    path: &'a Path,
    destination: &'a Path,
}

fn publication(
    result: Result<Review, String>,
    approval: &Approval,
    staged: &Path,
    destination: &Path,
) -> Result<Finished, String> {
    let review = result?;
    if !same_report(&approval.data, &review.data) || review.outcome == Outcome::Invalid {
        return Ok(Finished::Changed(review));
    }
    if !review.written {
        return Err(incompatible());
    }
    publish(staged, destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            "That destination already exists. Choose a new folder name.".into()
        } else {
            format!("Could not publish to {}. {error}", destination.display())
        }
    })?;
    Ok(Finished::Written(destination.to_owned()))
}

// The destination and write instructions change when a preview becomes a staged write.
fn same_report(reviewed: &Conversion, rerun: &Conversion) -> bool {
    if reviewed.readiness() != rerun.readiness() {
        return false;
    }
    match (reviewed, rerun) {
        (
            Conversion::Import { report: a, .. } | Conversion::RefusedImport { report: a, .. },
            Conversion::Import { report: b, .. } | Conversion::RefusedImport { report: b, .. },
        ) => a == b,
        (Conversion::Export(a), Conversion::Export(b)) => {
            a.target == b.target
                && a.source_root == b.source_root
                && a.report == b.report
                && a.diagnostics == b.diagnostics
        }
        _ => false,
    }
}

async fn run_cli(
    source: &Source,
    format: Option<Format>,
    output: Option<Stage<'_>>,
    partial: bool,
) -> Result<Review, String> {
    let invocation = StructuredInvocation {
        command: source.direction.command(),
        invocation_id: None,
    };
    let mut command = Command::new(source.cli.path()?);
    command.kill_on_drop(true).stdin(Stdio::null()).args([
        invocation.command.wire_name(),
        "--format",
        "structured",
    ]);
    if let Some(format) = format {
        let option = match source.direction {
            Direction::Import => "--from",
            Direction::Export => "--to",
        };
        command.args([option, format.wire()]);
    }
    if let Some(mapping) = &source.mapping {
        let mapping = std::path::absolute(mapping)
            .map_err(|error| format!("Cannot resolve the field mapping. {error}"))?;
        command.arg("--mapping").arg(mapping);
    }
    if let Some(output) = output {
        command.arg("--output").arg(output.path);
        if source.direction == Direction::Import {
            command.arg("--guide-root").arg(output.destination);
        }
    }
    if partial {
        command.arg("--accept-partial");
    }
    let input = std::path::absolute(&source.path)
        .map_err(|error| format!("Cannot resolve the source. {error}"))?;
    let result = command.arg(input).output().await.map_err(|error| {
        format!("Could not run Recite. Install a compatible Recite CLI and retry. {error}")
    })?;
    match invocation
        .decode(&result.stdout, result.status.code())
        .map_err(|_| incompatible())?
    {
        Response::Error(error) => Err(command_error(error.code, error.path.as_ref())),
        Response::Result { status, data } => Review::read(data, status, source.direction, format),
    }
}

fn command_error(code: ErrorCode, path: Option<&MachinePathProjection>) -> String {
    let action = match code {
        ErrorCode::Read => "Check that the source exists and you can read it.",
        ErrorCode::Write => "Check the destination folder and its permissions.",
        ErrorCode::ImportInputsMissing => {
            "Choose a file or a folder that contains a supported project."
        }
        ErrorCode::ImportFormatsMixed => "Select a format below, or choose one source project.",
        ErrorCode::ImportFormatUnknown => {
            "Select the source format below, or choose another source."
        }
        _ => "Check the source and format, then retry. Run the Recite CLI for details.",
    };
    if let Some(MachinePathProjection::Utf8(path)) = path {
        format!("Recite could not convert {path} ({code}). {action}")
    } else {
        format!("Recite could not complete the conversion ({code}). {action}")
    }
}
