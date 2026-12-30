//! Preview and publish new projects using the CLI's structured conversion contract.
mod executable;
mod publish;
mod report;
#[cfg(test)]
mod tests;

use self::publish::{destination, publish};
pub(crate) use executable::Cli;
use report::incompatible;
pub use report::{Finding, Outcome, Review};
use serde_json::Value;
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
    fn command(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::Export => "export",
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

    fn from_wire(value: &str) -> Option<Self> {
        Self::IMPORT
            .into_iter()
            .find(|format| format.wire() == value)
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
    data: Arc<Value>,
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

fn same_report(reviewed: &Value, rerun: &Value) -> bool {
    reviewed["report"] == rerun["report"] && reviewed["diagnostics"] == rerun["diagnostics"]
}

async fn run_cli(
    source: &Source,
    format: Option<Format>,
    output: Option<Stage<'_>>,
    partial: bool,
) -> Result<Review, String> {
    let operation = source.direction.command();
    let mut command = Command::new(source.cli.path()?);
    command
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .args([operation, "--format", "structured"]);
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
    let mut lines = result
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty());
    let mut record = || -> Result<Value, String> {
        let value: Value = serde_json::from_slice(lines.next().ok_or_else(incompatible)?)
            .map_err(|_| incompatible())?;
        if value["version"] == 1 && value["command"] == operation {
            Ok(value)
        } else {
            Err(incompatible())
        }
    };
    let started = record()?;
    let terminal = record()?;
    if started["event"] != "command.started"
        || started["sequence"] != 0
        || terminal["sequence"] != 1
        || lines.next().is_some()
        || terminal["exit_code"].as_i64() != result.status.code().map(i64::from)
    {
        return Err(incompatible());
    }
    match terminal["event"].as_str() {
        Some("command.error") => Err(command_error(&terminal["error"])),
        Some("command.result") => Review::read(terminal, source.direction, format),
        _ => Err(incompatible()),
    }
}

fn command_error(error: &Value) -> String {
    let code = error["code"].as_str().unwrap_or("unknown");
    let action = match code {
        "read" => "Check that the source exists and you can read it.",
        "write" => "Check the destination folder and its permissions.",
        "import_inputs_missing" => "Choose a file or a folder that contains a supported project.",
        "import_formats_mixed" => "Select a format below, or choose one source project.",
        "import_format_unknown" => "Select the source format below, or choose another source.",
        _ => "Check the source and format, then retry. Run the Recite CLI for details.",
    };
    if let Some(path) = error["path"]["value"].as_str() {
        format!("Recite could not convert {path} ({code}). {action}")
    } else {
        format!("Recite could not complete the conversion ({code}). {action}")
    }
}
