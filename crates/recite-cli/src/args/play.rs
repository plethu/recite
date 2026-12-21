//! Arguments for `recite play`.

use std::path::PathBuf;

use clap::Args;

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum PlayUi {
    Auto,
    Tui,
    Plain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum PlayKeymap {
    Standard,
    Vim,
}

#[derive(Debug, Args)]
pub(crate) struct PlayArgs {
    #[arg(value_name = "PATH")]
    pub(crate) target: Option<PathBuf>,
    #[arg(long)]
    pub(crate) scene: Option<String>,
    #[arg(long)]
    pub(crate) block: Option<String>,
    #[arg(long, value_name = "FIXTURE")]
    pub(crate) record: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = PlayUi::Auto)]
    pub(crate) ui: PlayUi,
    #[arg(long, value_enum)]
    pub(crate) keymap: Option<PlayKeymap>,
    #[arg(long)]
    pub(crate) locale: Option<String>,
    #[arg(long)]
    pub(crate) catalog: Vec<String>,
}
