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
    /// List the IDs that would be added without changing any file.
    #[arg(long, conflicts_with = "check")]
    pub(crate) dry_run: bool,
    /// Change nothing; fail when any line or choice has no stable ID.
    #[arg(long)]
    pub(crate) check: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CheckIdsArgs {
    #[command(flatten)]
    pub(crate) inputs: InputArgs,
    /// Git revision whose stable IDs must still exist, such as the last release tag.
    #[arg(long, value_name = "REF")]
    pub(crate) since: Option<String>,
    /// Stable ID intentionally removed since `--since`; repeat for each ID.
    #[arg(long = "allow-removed", value_name = "ID", requires = "since")]
    pub(crate) allow_removed: Vec<String>,
}

/// The project an ID edit reads: explicit sources, or the nearest manifest's.
#[derive(Debug, Args)]
pub(crate) struct IdProjectArgs {
    /// `.recite` files or directories forming the whole project.
    #[arg(value_name = "PATHS")]
    pub(crate) paths: Vec<PathBuf>,
    /// Dialogue PO catalogue to update besides `[discovery].catalogs`.
    #[arg(long = "catalog", value_name = "PATH")]
    pub(crate) catalogs: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct RenameIdArgs {
    /// Stable ID to change, or `PATH:LINE` of its header.
    #[arg(value_name = "TARGET")]
    pub(crate) target: String,
    /// New stable ID.
    #[arg(value_name = "NEW_ID")]
    pub(crate) new_id: String,
    #[command(flatten)]
    pub(crate) project: IdProjectArgs,
}

#[derive(Debug, Args)]
pub(crate) struct RenameBlockArgs {
    /// Block to rename, or `FILE::BLOCK` when several files define it.
    #[arg(value_name = "BLOCK")]
    pub(crate) block: String,
    /// New block name.
    #[arg(value_name = "NEW_NAME")]
    pub(crate) new_name: String,
    /// `.recite` files or directories forming the whole project.
    #[arg(value_name = "PATHS")]
    pub(crate) paths: Vec<PathBuf>,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct ReassignIdArgs {
    /// Stable ID to change, or `PATH:LINE` of its header.
    #[arg(value_name = "TARGET")]
    pub(crate) target: String,
    #[command(flatten)]
    pub(crate) project: IdProjectArgs,
}
