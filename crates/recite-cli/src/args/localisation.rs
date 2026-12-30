//! Arguments for `catalog` and `recording`: dialogue catalogues and recording handoffs.

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Debug, Subcommand)]
pub(crate) enum CatalogCommand {
    Status(CatalogStatusArgs),
    Refresh(CatalogProjectArgs),
}

/// The project whose sources and catalogues are compared.
#[derive(Debug, Args)]
pub(crate) struct CatalogProjectArgs {
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[arg(long = "catalog", value_name = "PATH")]
    pub(crate) catalogs: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct CatalogStatusArgs {
    #[command(flatten)]
    pub(crate) project: CatalogProjectArgs,
    #[arg(long)]
    pub(crate) check: bool,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum ReportFormat {
    Text,
    Json,
}

#[derive(Debug, Subcommand)]
pub(crate) enum RecordingCommand {
    Status(RecordingStatusArgs),
    Export(RecordingExportArgs),
    Import(RecordingImportArgs),
}

/// The recording language: the source, or one dialogue locale with a catalogue.
#[derive(Debug, Args)]
pub(crate) struct RecordingLanguageArgs {
    #[arg(long)]
    pub(crate) locale: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct RecordingStatusArgs {
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[command(flatten)]
    pub(crate) language: RecordingLanguageArgs,
    #[arg(long)]
    pub(crate) check: bool,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}

#[derive(Debug, Args)]
pub(crate) struct RecordingExportArgs {
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[command(flatten)]
    pub(crate) language: RecordingLanguageArgs,
    #[arg(long = "block", value_name = "BLOCK")]
    pub(crate) blocks: Vec<String>,
    #[arg(long = "state", value_enum, value_name = "STATE")]
    pub(crate) states: Vec<ExportState>,
    #[arg(long, value_name = "NAME", default_value = "")]
    pub(crate) handoff: String,
    #[arg(long, value_enum, default_value_t = HandoffFormat::Csv)]
    pub(crate) format: HandoffFormat,
    #[arg(long, value_name = "PATH")]
    pub(crate) output: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct RecordingImportArgs {
    #[arg(value_name = "FILE")]
    pub(crate) file: PathBuf,
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[command(flatten)]
    pub(crate) language: RecordingLanguageArgs,
    #[arg(long, value_enum)]
    pub(crate) format: Option<HandoffFormat>,
    #[arg(long)]
    pub(crate) apply: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum HandoffFormat {
    Csv,
    Json,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum ExportState {
    ToRecord,
    Stale,
    Recorded,
    Approved,
}
