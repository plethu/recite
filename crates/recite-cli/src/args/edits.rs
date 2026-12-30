//! Arguments for `recite id` and `recite block`, which edit a project's sources in place.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::{InputArgs, OutputFormat};

#[derive(Debug, Subcommand)]
pub(crate) enum IdCommand {
    Check(CheckIdsArgs),
    Assign(AssignIdsArgs),
    Rename(RenameIdArgs),
    Reassign(ReassignIdArgs),
}

#[derive(Debug, Subcommand)]
pub(crate) enum BlockCommand {
    Rename(RenameBlockArgs),
}

#[derive(Debug, Args)]
pub(crate) struct AssignIdsArgs {
    #[command(flatten)]
    pub(crate) inputs: InputArgs,
    #[arg(long, conflicts_with = "check")]
    pub(crate) dry_run: bool,
    #[arg(long)]
    pub(crate) check: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CheckIdsArgs {
    #[command(flatten)]
    pub(crate) inputs: InputArgs,
    #[arg(long, value_name = "REF")]
    pub(crate) since: Option<String>,
    #[arg(long = "allow-removed", value_name = "ID", requires = "since")]
    pub(crate) allow_removed: Vec<String>,
}

/// The project an ID edit reads: explicit sources, or the nearest manifest's.
#[derive(Debug, Args)]
pub(crate) struct IdProjectArgs {
    #[arg(value_name = "PATHS")]
    pub(crate) paths: Vec<PathBuf>,
    #[arg(long = "catalog", value_name = "PATH")]
    pub(crate) catalogs: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct RenameIdArgs {
    #[arg(value_name = "TARGET")]
    pub(crate) target: String,
    #[arg(value_name = "NEW_ID")]
    pub(crate) new_id: String,
    #[command(flatten)]
    pub(crate) project: IdProjectArgs,
}

#[derive(Debug, Args)]
pub(crate) struct RenameBlockArgs {
    #[arg(value_name = "BLOCK")]
    pub(crate) block: String,
    #[arg(value_name = "NEW_NAME")]
    pub(crate) new_name: String,
    #[arg(value_name = "PATHS")]
    pub(crate) paths: Vec<PathBuf>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct ReassignIdArgs {
    #[arg(value_name = "TARGET")]
    pub(crate) target: String,
    #[command(flatten)]
    pub(crate) project: IdProjectArgs,
}
