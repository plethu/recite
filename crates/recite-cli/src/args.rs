use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

mod edits;
mod localisation;
mod save;
pub(crate) use edits::{
    AssignIdsArgs, BlockCommand, CheckIdsArgs, IdCommand, IdProjectArgs, RenameBlockArgs,
};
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
    Fmt(FmtArgs),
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
    /// Blocks, the beats a scene is made of.
    #[command(subcommand)]
    Block(BlockCommand),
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
    Report(ReportArgs),
    Play(PlayArgs),
    Bench(BenchArgs),
    Completions(CompletionsArgs),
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
    /// Apply spelling fixes that have exactly one suggestion; readable output only.
    #[arg(long, conflicts_with = "format")]
    pub(crate) fix: bool,
    /// With --fix, list the fixes without writing them.
    #[arg(long, requires = "fix")]
    pub(crate) dry_run: bool,
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct FmtArgs {
    /// Change nothing; fail when any file is not in the canonical layout.
    #[arg(long)]
    pub(crate) check: bool,
    /// Print readable text, or one JSON record per line for editors and CI.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    /// Identifier to copy into each structured record.
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    /// Sources to format; defaults to the sources of the project here.
    pub(crate) paths: Vec<PathBuf>,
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
    Upgrade(ProjectUpgradeArgs),
}

#[derive(Debug, Args)]
pub(crate) struct InputArgs {
    pub(crate) paths: Vec<PathBuf>,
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
pub(crate) struct ProjectUpgradeArgs {
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[arg(long, value_name = "TOML")]
    pub(crate) schema_source: Option<PathBuf>,
    #[arg(long)]
    pub(crate) dry_run: bool,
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
pub(crate) struct CompletionsArgs {
    pub(crate) shell: clap_complete::Shell,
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
    pub(crate) asset: Option<PathBuf>,
    #[arg(long)]
    pub(crate) block: Option<String>,
    #[arg(long)]
    pub(crate) fixture: Option<PathBuf>,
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

/// How many runtime operations a coverage run takes before it stops, so a fixture that loops
/// still reports what it reached.
pub(crate) const COVERAGE_MAX_STEPS: u32 = 10_000;

#[derive(Debug, Args)]
pub(crate) struct CoverageArgs {
    pub(crate) asset: Option<PathBuf>,
    #[arg(long)]
    pub(crate) block: Option<String>,
    #[arg(long)]
    pub(crate) fixture: Vec<PathBuf>,
    #[arg(long)]
    pub(crate) require: Option<PathBuf>,
    #[arg(long, default_value_t = COVERAGE_MAX_STEPS, value_parser = clap::value_parser!(u32).range(1..))]
    pub(crate) max_steps: u32,
    #[arg(long, value_enum, default_value_t = ReportFormat::Text)]
    pub(crate) format: ReportFormat,
}

#[derive(Debug, Args)]
pub(crate) struct ReportArgs {
    #[arg(long, value_name = "REF")]
    pub(crate) since: String,
    #[arg(value_name = "PROJECT_ROOT", default_value = ".")]
    pub(crate) project_root: PathBuf,
    #[arg(long, value_enum, default_value_t = ChangeReportFormat::Text)]
    pub(crate) format: ChangeReportFormat,
}

/// Unlike [`ReportFormat`], a change report can also be Markdown, for a pull request comment.
#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub(crate) enum ChangeReportFormat {
    Text,
    Markdown,
    Json,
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
