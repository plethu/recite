//! Arguments for `recite export` and `recite stats`.

use std::path::PathBuf;

use clap::Args;
use recite_compiler::authoring::READ_ALOUD_WORDS_PER_MINUTE;

use super::ReportFormat;
use crate::commands::ExportGame;

/// Which of a project's blocks a script holds, and in which language.
#[derive(Debug, Args)]
pub(crate) struct ScriptSelectionArgs {
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[arg(long)]
    pub(crate) locale: Option<String>,
    #[arg(long = "scene", value_name = "SCENE")]
    pub(crate) scenes: Vec<String>,
    #[arg(long = "block", value_name = "BLOCK")]
    pub(crate) blocks: Vec<String>,
}

#[derive(Debug, Args)]
pub(crate) struct ExportArgs {
    #[command(flatten)]
    pub(crate) selection: ScriptSelectionArgs,
    #[arg(long, value_enum, default_value_t = ExportFormat::Script)]
    pub(crate) format: ExportFormat,
    #[arg(short, long, value_name = "PATH")]
    pub(crate) output: Option<PathBuf>,
    #[arg(long, requires = "output")]
    pub(crate) accept_partial: bool,
    #[arg(long, value_enum)]
    pub(crate) game: Option<ExportGame>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum ExportFormat {
    Script,
    Ink,
    Json,
    Twee,
    Yarn,
}

#[derive(Debug, Args)]
pub(crate) struct StatsArgs {
    #[command(flatten)]
    pub(crate) selection: ScriptSelectionArgs,
    #[arg(
        long,
        value_name = "WORDS",
        default_value_t = READ_ALOUD_WORDS_PER_MINUTE,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub(crate) pace: u32,
    #[arg(long, value_name = "COUNT", default_value_t = 5)]
    pub(crate) longest: usize,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}
