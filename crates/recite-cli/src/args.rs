use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

mod localisation;
mod save;
pub(crate) use localisation::{
    CatalogCommand, CatalogProjectArgs, CatalogStatusArgs, ExportState, HandoffFormat,
    RecordingCommand, RecordingExportArgs, RecordingImportArgs, RecordingStatusArgs, ReportFormat,
};
use recite_core::DiagnosticCategory;
pub(crate) use save::{SaveCommand, SaveImpactArgs, SaveInspectArgs};

#[derive(Debug, Parser)]
#[command(name = "recite", version)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    New(NewArgs),
    Validate(ValidateArgs),
    /// Spelling and grammar in dialogue prose.
    #[command(subcommand)]
    Prose(ProseCommand),
    Compile(CompileArgs),
    Extract(ExtractArgs),
    /// Dialogue PO catalogues and their review state.
    #[command(subcommand)]
    Catalog(CatalogCommand),
    /// Recording handoffs and returned takes.
    #[command(subcommand)]
    Recording(RecordingCommand),
    /// Stable line and choice IDs.
    #[command(subcommand)]
    Id(IdCommand),
    /// Schema manifests and their producers.
    #[command(subcommand)]
    Schema(SchemaCommand),
    /// Project manifests and compiled-asset freshness.
    #[command(subcommand)]
    Project(ProjectCommand),
    /// Players' saved sessions across dialogue patches.
    #[command(subcommand)]
    Save(SaveCommand),
    Explain(ExplainArgs),
    Watch(WatchArgs),
    Run(RuntimeArgs),
    Trace(TraceArgs),
    Coverage(CoverageArgs),
    Play(PlayArgs),
    Bench(BenchArgs),
    /// Inspect a bounded migration; write only with --output.
    Import(crate::migration::ImportArgs),
}

#[derive(Debug, Subcommand)]
pub(crate) enum ProseCommand {
    Check(ProseCheckArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ProseCheckArgs {
    /// Select human-readable or version-1 newline-delimited structured output.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Caller-owned identifier copied into each structured protocol record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum IdCommand {
    Check(CheckIdsArgs),
    Assign(AssignIdsArgs),
    Rename(RenameIdArgs),
    Reassign(ReassignIdArgs),
}

#[derive(Debug, Subcommand)]
pub(crate) enum SchemaCommand {
    Inspect(InspectSchemaArgs),
    Export(ExportSchemaArgs),
    Check(ProducerFreshnessArgs),
}

#[derive(Debug, Subcommand)]
pub(crate) enum ProjectCommand {
    Validate(ProjectValidateArgs),
}

#[derive(Debug, Args)]
pub(crate) struct InputArgs {
    pub(crate) paths: Vec<PathBuf>,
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
pub(crate) struct ReassignIdArgs {
    /// Stable ID to change, or `PATH:LINE` of its header.
    #[arg(value_name = "TARGET")]
    pub(crate) target: String,
    #[command(flatten)]
    pub(crate) project: IdProjectArgs,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum OutputFormat {
    Human,
    Structured,
}

/// Diagnostic categories `validate --only` can focus on.
#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum ValidateOnly {
    Markup,
    Metadata,
}

impl ValidateOnly {
    pub(crate) const fn category(self) -> DiagnosticCategory {
        match self {
            Self::Markup => DiagnosticCategory::Markup,
            Self::Metadata => DiagnosticCategory::Metadata,
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct ValidateArgs {
    /// Schema manifest whose declarations, metadata and markup policy are checked.
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    /// Report only this diagnostic category; syntax errors are always reported.
    #[arg(long, value_enum, value_name = "CATEGORY")]
    pub(crate) only: Option<ValidateOnly>,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    /// Sources to read; defaults to the sources of the project here.
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct ProjectValidateArgs {
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[arg(long)]
    pub(crate) fresh: bool,
}

#[derive(Debug, Args)]
pub(crate) struct ProducerFreshnessArgs {
    /// Project to check: its declared schema against a fresh export from its producer.
    #[arg(conflicts_with_all = ["expected", "actual"])]
    pub(crate) project_root: Option<PathBuf>,
    /// Previously exported manifest containing expected producer fingerprints.
    #[arg(long)]
    pub(crate) expected: Option<PathBuf>,
    /// Current producer export to compare with the expected manifest.
    #[arg(long)]
    pub(crate) actual: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct InspectSchemaArgs {
    /// Standalone Recite TOML or generated schema manifest JSON.
    pub(crate) schema: PathBuf,
}

#[derive(Debug, Args)]
pub(crate) struct ExportSchemaArgs {
    /// Standalone Recite TOML or generated schema manifest JSON.
    #[arg(long)]
    pub(crate) schema: PathBuf,
    /// Canonical generated schema manifest JSON destination.
    #[arg(long)]
    pub(crate) output: PathBuf,
    /// Engine producer kind that owns the generated manifest.
    #[arg(long, requires = "producer_id")]
    pub(crate) producer_kind: Option<String>,
    /// Stable engine registration or resource ID, independent of file path.
    #[arg(long, requires = "producer_kind")]
    pub(crate) producer_id: Option<String>,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct WatchArgs {
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    /// After each build, report where saves from this git revision or
    /// compiled asset resume. Readable output only.
    #[arg(long, value_name = "REF|ASSET")]
    pub(crate) baseline: Option<String>,
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
}

#[derive(Debug, Args)]
pub(crate) struct NewArgs {
    #[arg(default_value = ".")]
    pub(crate) path: PathBuf,
}

#[derive(Debug, Args)]
pub(crate) struct ExplainArgs {
    pub(crate) code: String,
}

#[derive(Debug, Args)]
pub(crate) struct CompileArgs {
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    /// Sources to read; defaults to the sources of the project here.
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct ExtractArgs {
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    /// Sources to read; defaults to the sources of the project here.
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct RuntimeArgs {
    pub(crate) asset: PathBuf,
    #[arg(long)]
    pub(crate) block: Option<String>,
    #[arg(long)]
    pub(crate) fixture: PathBuf,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct TraceArgs {
    #[command(flatten)]
    pub(crate) runtime: RuntimeArgs,
    #[arg(long)]
    pub(crate) metrics: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CoverageArgs {
    pub(crate) asset: PathBuf,
    #[arg(long)]
    pub(crate) block: Option<String>,
    #[arg(long)]
    pub(crate) fixture: Vec<PathBuf>,
    #[arg(long)]
    pub(crate) require: Option<PathBuf>,
    #[arg(long, default_value_t = 10_000, value_parser = clap::value_parser!(u32).range(1..))]
    pub(crate) max_steps: u32,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}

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
    #[arg(long, value_enum, default_value_t = PlayUi::Auto)]
    pub(crate) ui: PlayUi,
    #[arg(long, value_enum)]
    pub(crate) keymap: Option<PlayKeymap>,
    #[arg(long)]
    pub(crate) locale: Option<String>,
    #[arg(long)]
    pub(crate) catalog: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum BenchFormat {
    Json,
    Markdown,
}

#[derive(Debug, Args)]
pub(crate) struct BenchArgs {
    #[arg(default_value = ".")]
    pub(crate) target: String,
    #[arg(long)]
    pub(crate) scale: Vec<String>,
    #[arg(long)]
    pub(crate) group: Vec<String>,
    #[arg(long, value_enum, default_value_t = BenchFormat::Markdown)]
    pub(crate) format: BenchFormat,
    #[arg(long)]
    pub(crate) output: Option<PathBuf>,
    #[arg(long)]
    pub(crate) baseline: Option<PathBuf>,
    #[arg(long, default_value_t = 3)]
    pub(crate) samples: usize,
}
