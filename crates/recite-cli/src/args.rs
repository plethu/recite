use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::commands::publish_conversion::PublishConversionArgs;
use crate::commands::upgrade::UpgradeArgs;

mod edits;
mod localisation;
mod play;
mod save;
mod script;
pub(crate) use edits::{
    AssignIdsArgs, BlockCommand, CheckIdsArgs, IdCommand, IdProjectArgs, RenameBlockArgs,
};
pub(crate) use localisation::{
    CatalogCommand, CatalogProjectArgs, CatalogStatusArgs, ExportState, HandoffFormat,
    RecordingCommand, RecordingExportArgs, RecordingImportArgs, RecordingStatusArgs, ReportFormat,
};
pub(crate) use play::{PlayArgs, PlayKeymap, PlayUi};
use recite_core::DiagnosticCategory;
pub(crate) use save::{SaveCommand, SaveImpactArgs, SaveInspectArgs};
pub(crate) use script::{ExportArgs, ExportTarget, ScriptSelectionArgs, StatsArgs};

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
    #[command(subcommand)]
    Prose(ProseCommand),
    Fmt(FmtArgs),
    Compile(CompileArgs),
    Extract(ExtractArgs),
    #[command(subcommand)]
    Catalog(CatalogCommand),
    #[command(subcommand)]
    Recording(RecordingCommand),
    #[command(subcommand)]
    Id(IdCommand),
    #[command(subcommand)]
    Block(BlockCommand),
    #[command(subcommand)]
    Schema(SchemaCommand),
    #[command(subcommand)]
    Project(ProjectCommand),
    Upgrade(UpgradeArgs),
    #[command(subcommand)]
    Save(SaveCommand),
    Explain(ExplainArgs),
    Watch(WatchArgs),
    Lsp {
        #[arg(long)]
        stdio: bool,
    },
    Run(RuntimeArgs),
    Trace(TraceArgs),
    Coverage(CoverageArgs),
    Report(ReportArgs),
    Export(ExportArgs),
    Stats(StatsArgs),
    Play(PlayArgs),
    Bench(BenchArgs),
    Completions(CompletionsArgs),
    Import(crate::migration::ImportArgs),
    #[command(hide = true)]
    PublishConversion(PublishConversionArgs),
}

#[derive(Debug, Subcommand)]
pub(crate) enum ProseCommand {
    Check(ProseCheckArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ProseCheckArgs {
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    #[arg(long, conflicts_with = "format")]
    pub(crate) fix: bool,
    #[arg(long, requires = "fix")]
    pub(crate) dry_run: bool,
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct FmtArgs {
    #[arg(long)]
    pub(crate) check: bool,
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum SchemaCommand {
    Inspect(InspectSchemaArgs),
    Export(ExportSchemaArgs),
    Check(ProducerFreshnessArgs),
    Bindings(SchemaBindingsArgs),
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
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    #[arg(long, value_enum, value_name = "CATEGORY")]
    pub(crate) only: Option<ValidateOnly>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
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
    #[arg(conflicts_with_all = ["expected", "actual"])]
    pub(crate) project_root: Option<PathBuf>,
    #[arg(long)]
    pub(crate) expected: Option<PathBuf>,
    #[arg(long)]
    pub(crate) actual: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct InspectSchemaArgs {
    pub(crate) schema: PathBuf,
}

#[derive(Debug, Args)]
pub(crate) struct SchemaBindingsArgs {
    pub(crate) project_root: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct ExportSchemaArgs {
    #[arg(long)]
    pub(crate) schema: PathBuf,
    #[arg(long)]
    pub(crate) output: PathBuf,
    #[arg(long, requires = "producer_id")]
    pub(crate) producer_kind: Option<String>,
    #[arg(long, requires = "producer_kind")]
    pub(crate) producer_id: Option<String>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct WatchArgs {
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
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
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct ExtractArgs {
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    #[arg(long)]
    pub(crate) schema: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
    #[arg(long)]
    pub(crate) invocation_id: Option<String>,
    pub(crate) paths: Vec<PathBuf>,
}

#[derive(Clone, Debug, Args)]
pub(crate) struct RuntimeArgs {
    pub(crate) asset: Option<PathBuf>,
    #[arg(long)]
    pub(crate) block: Option<String>,
    #[arg(long)]
    pub(crate) fixture: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    pub(crate) format: OutputFormat,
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
    #[arg(long, conflicts_with_all = ["asset", "block", "fixture"])]
    pub(crate) generate_missing: bool,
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
