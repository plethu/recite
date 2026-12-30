use serde::{Deserialize, Serialize};

/// An exact, machine-readable representation of the lexical input path.
///
/// Display paths intentionally remain a separate compatibility surface for
/// human diagnostics. This representation does not replace separators or
/// apply lossy Unicode conversion, so distinct inputs remain distinct.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "encoding", content = "value", rename_all = "snake_case")]
pub enum MachinePathProjection {
    Utf8(String),
    #[cfg(unix)]
    UnixBytes(String),
    #[cfg(windows)]
    WindowsWtf16(Vec<u16>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, strum::EnumIter)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    Input,
    Io,
    Schema,
    Compilation,
    Asset,
    Fixture,
    Runtime,
    Localisation,
    Configuration,
    Serialization,
    Project,
    Watch,
    Benchmark,
    Unsupported,
    Internal,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, strum::EnumIter, strum::Display,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ErrorCode {
    Import,
    ImportJson,
    ImportInputsMissing,
    ImportFormatUnknown,
    ImportFormatsMixed,
    ImportPathNotUtf8,
    ImportInputRepeated,
    ImportDestinationShared,
    Export,
    ExportTargetMissing,
    ExportOption,
    CoreValue,
    Compile,
    CompiledValue,
    DecodeAsset,
    Diagnostics,
    DiagnosticRendering,
    DialogueCatalogConflict,
    DialogueCatalogPluralFormsConflict,
    DialogueCatalogMalformed,
    DialogueCatalogInvalid,
    DialogueCatalogMissingLocale,
    DialogueCatalogSpecInvalid,
    DialogueLocaleInvalid,
    DiagnosticCodeMalformed,
    DiagnosticCodeUnknown,
    FixtureChoiceIndexOutOfRange,
    FixtureChoiceNotInPrompt,
    AmbiguousFixtureChoice,
    FixtureToml,
    AssetMetadata,
    AssetNotFile,
    Io,
    MalformedCompiledAsset,
    MissingPath,
    InvalidProjectRoot,
    MissingFixtureChoice,
    FixtureConditionValuesUsedUp,
    FixtureChoicesUsedUp,
    FixtureReplyNotOffered,
    FixtureReplyUnavailable,
    FixtureRepliesUsedUp,
    FixtureRepliesLeftOver,
    NoInputs,
    FormatUnsafe,
    StableIdBaseline,
    StableIdEdit,
    BlockUnknown,
    BlockAmbiguous,
    BlockNameTaken,
    BlockNameInvalid,
    BlockUnchanged,
    BlockNameShared,
    OutputOverwritesInput,
    SchemaSourceMismatch,
    SchemaSourceUnneeded,
    Upgrade,
    PlayEof,
    PlayInvalidInput,
    PlayInterrupted,
    PlayTuiRequiresTerminal,
    Read,
    ReadDirectory,
    Runtime,
    Preview,
    BlockingEffectNeedsAcknowledgement,
    Bench,
    Benchmark,
    BenchJson,
    TraceJson,
    SchemaInspection,
    SchemaBindings,
    UserConfig,
    ProjectDiscovery,
    ProjectSchema,
    UiCatalog,
    Watch,
    WatchCoordinator,
    WatchRecovery,
    Write,
    WatchPreparation,
    WatchPublisher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, strum::EnumIter)]
#[serde(rename_all = "snake_case")]
pub enum ErrorOperation {
    Validate,
    CheckProse,
    Compile,
    Extract,
    Run,
    Trace,
    Watch,
    LoadAsset,
    LoadCatalog,
    LoadFixture,
    InspectAsset,
    ResolvePath,
    CollectInputs,
    WriteOutput,
    Read,
    ReadDirectory,
    AcknowledgeEffect,
    SelectFixtureChoice,
    Write,
    DiscoverProject,
    StartWatcher,
    WatchProject,
    Build,
    ReadProjectInput,
    ResolveSchema,
    LoadSchema,
    PrepareInputs,
    ValidateProject,
    PrepareRequest,
    PrepareTargets,
    PrepareProject,
    PreparePublisher,
    ResolveProjectRoot,
    ValidateTarget,
    ExportSchema,
    RenameBlock,
    Format,
    Import,
    Export,
    Dispatch,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StructuredError<D> {
    pub category: ErrorCategory,
    pub code: ErrorCode,
    pub operation: ErrorOperation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<MachinePathProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_path: Option<MachinePathProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<D>,
}
