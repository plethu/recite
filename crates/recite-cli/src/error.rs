use crate::dialogue_locale::DialogueCatalogMalformedReason;
use crate::schema_inspection::error;
use recite_core::compiled::CompiledAssetDecodeError;
use std::io;
use std::path::PathBuf;

mod block_rename;
mod conversions;
mod display;
mod import_input;
mod localisation;
mod project_defaults;
mod save;
mod stable_id_edit;
mod user_message;

pub(crate) use block_rename::BlockRenameError;
pub(crate) use import_input::ImportInputError;

/// Why `project upgrade` refused a `--schema-source`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SchemaSourceRefusal {
    /// The project names no schema, so its lines need no declarations.
    Unneeded,
    /// The file's export is not the schema the project names.
    Mismatch,
}
pub(crate) use localisation::LocalisationError;
pub(crate) use project_defaults::ProjectDefaultError;
pub(crate) use save::SaveError;
pub(crate) use stable_id_edit::StableIdEditError;

#[derive(Debug)]
pub(crate) enum CliError {
    Import(recite_import::ImportError),
    ImportInput(ImportInputError),
    ImportJson(serde_json::Error),
    Core(recite_core::CoreValueError),
    Compile(recite_compiler::compile::CompileError),
    CompiledValue(recite_core::compiled::CompiledValueError),
    DecodeAsset {
        path: PathBuf,
        source: CompiledAssetDecodeError,
    },
    Diagnostics,
    DiagnosticRendering {
        source: String,
    },
    DialogueCatalogInvalid {
        path: PathBuf,
        source: recite_adapter::AdapterError,
    },
    DialogueCatalogConflict {
        path: PathBuf,
        locale: recite_core::LocaleId,
        context: String,
        source_text: String,
    },
    DialogueCatalogPluralFormsConflict {
        path: PathBuf,
        locale: recite_core::LocaleId,
        existing: String,
        provided: String,
    },
    DialogueCatalogMalformed {
        path: PathBuf,
        line: usize,
        reason: DialogueCatalogMalformedReason,
    },
    DialogueCatalogMissingLocale,
    DialogueCatalogSpecInvalid {
        spec: String,
    },
    DialogueLocaleInvalid {
        field: &'static str,
        source: recite_core::InvalidLocaleId,
    },
    DiagnosticCodeMalformed {
        code: String,
        suggestion: Option<String>,
    },
    DiagnosticCodeUnknown {
        code: String,
        suggestion: Option<String>,
    },
    FixtureChoiceIndexOutOfRange {
        index: usize,
        choice_count: usize,
        prompt_keys: Vec<String>,
    },
    FixtureChoiceNotInPrompt {
        choice: String,
        prompt_keys: Vec<String>,
    },
    AmbiguousFixtureChoice {
        block: String,
        prompt_count: usize,
    },
    FixtureToml {
        path: PathBuf,
        source: toml::de::Error,
    },
    CoverageRequirements {
        path: PathBuf,
        source: toml::de::Error,
    },
    AssetMetadata {
        path: PathBuf,
        source: io::Error,
    },
    AssetNotFile {
        path: PathBuf,
    },
    Io(io::Error),
    MalformedCompiledAsset {
        reason: String,
    },
    MissingPath(PathBuf),
    InvalidProjectRoot(PathBuf),
    MissingFixtureChoice {
        prompt_keys: Vec<String>,
    },
    NoInputs,
    /// The formatter refused its own output for this file, so nothing was written.
    FormatUnsafe {
        path: PathBuf,
    },
    /// Something a command takes from the project when it is not passed.
    ProjectDefault(ProjectDefaultError),
    StableIdBaseline {
        reference: String,
        detail: String,
    },
    StableIdEdit(StableIdEditError),
    BlockRename(BlockRenameError),
    Localisation(LocalisationError),
    Save(SaveError),
    OutputOverwritesInput {
        output: PathBuf,
        input: PathBuf,
    },
    PlayEof {
        field: &'static str,
    },
    PlayInvalidInput(String),
    PlayInterrupted,
    PlayTuiRequiresTerminal,
    Read {
        path: PathBuf,
        source: io::Error,
    },
    ReadDir {
        path: PathBuf,
        source: io::Error,
    },
    Runtime(recite_runtime::DialogueError),
    SessionSnapshot(recite_runtime::snapshot::DialogueSessionSnapshotError),
    Preview(recite_runtime::preview::PreviewError),
    BlockingEffectNeedsAcknowledgement {
        effect: String,
    },
    Bench {
        message: String,
    },
    #[cfg(feature = "bench")]
    Benchmark(recite_benchmarks::BenchmarkError),
    #[cfg_attr(
        not(feature = "bench"),
        allow(dead_code, reason = "only `recite bench` reads or writes its JSON")
    )]
    BenchJson(serde_json::Error),
    TraceJson(serde_json::Error),
    SchemaInspection(error::SchemaInspectionError),
    UserConfig {
        source: recite_config::ConfigError,
    },
    ProjectDiscovery {
        source: recite_config::ProjectDiscoveryError,
    },
    ProjectSchema {
        source: recite_config::ProjectSchemaError,
    },
    /// An upgrade that stopped for a reason other than the project's diagnostics.
    Upgrade(recite_compiler::authoring::ProjectUpgradeError),
    /// A `--schema-source` the upgrade can't use.
    SchemaSource {
        path: PathBuf,
        refusal: SchemaSourceRefusal,
    },
    UiCatalog {
        source: String,
    },
    Watch {
        message: String,
    },
    WatchPreparation {
        source: crate::watch::ProjectBuildPreparationError,
    },
    WatchPublisher {
        source: crate::watch::ProjectBuildPublisherError,
    },
    WatchCoordinator {
        source: recite_compiler::authoring::BuildRunError,
        recovery: Vec<crate::watch::ProjectBuildRecovery>,
    },
    WatchRecovery {
        source: Box<Self>,
        recovery: Vec<crate::watch::ProjectBuildRecovery>,
    },
    Write {
        path: PathBuf,
        source: io::Error,
    },
    /// A write of several files failed, and some replaced files couldn't get their originals back.
    WriteUnrestored {
        path: PathBuf,
        source: io::Error,
        /// Each replaced file with the path its original is still at.
        backups: Vec<(PathBuf, PathBuf)>,
    },
}

impl std::error::Error for CliError {}
