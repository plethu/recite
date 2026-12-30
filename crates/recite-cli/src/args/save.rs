//! Arguments for `recite save`.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::ReportFormat;

#[derive(Debug, Subcommand)]
pub(crate) enum SaveCommand {
    Impact(SaveImpactArgs),
    Inspect(SaveInspectArgs),
}

#[derive(Debug, Args)]
pub(crate) struct SaveImpactArgs {
    #[arg(value_name = "CANDIDATE", default_value = ".")]
    pub(crate) candidate: PathBuf,
    #[arg(long, value_name = "ASSET")]
    pub(crate) baseline: Option<PathBuf>,
    #[arg(long, value_name = "REF", conflicts_with = "baseline")]
    pub(crate) since: Option<String>,
    #[arg(long)]
    pub(crate) check: bool,
    #[arg(long = "allow-fallback", value_name = "BLOCK", requires = "check")]
    pub(crate) allow_fallback: Vec<String>,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}

#[derive(Debug, Args)]
pub(crate) struct SaveInspectArgs {
    #[arg(value_name = "SAVE")]
    pub(crate) save: PathBuf,
    #[arg(long, value_name = "ASSET")]
    pub(crate) asset: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}
