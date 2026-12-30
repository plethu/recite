use recite_compiler::authoring::PromptSite;
use recite_core::{ChoiceId, SourceSpan};
use serde::Serialize;

#[derive(Serialize)]
#[cfg_attr(test, derive(strum::EnumIter))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorCategory {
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
    #[cfg_attr(
        not(feature = "bench"),
        allow(dead_code, reason = "the error vocabulary is the same in every build")
    )]
    Benchmark,
    Unsupported,
    Internal,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(strum::EnumIter))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorCode {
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
    #[cfg_attr(
        not(feature = "bench"),
        allow(dead_code, reason = "the error vocabulary is the same in every build")
    )]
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

#[derive(Clone, Copy, Serialize)]
#[cfg_attr(test, derive(strum::EnumIter))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorOperation {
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

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(strum::EnumDiscriminants),
    strum_discriminants(derive(strum::EnumIter))
)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ErrorDetails {
    FixtureChoice {
        choice: String,
        prompt_keys: Vec<String>,
    },
    FixtureChoiceIndex {
        index: usize,
        choice_count: usize,
        prompt_keys: Vec<String>,
    },
    AmbiguousFixture {
        block: String,
        prompt_count: usize,
    },
    MissingFixtureChoice {
        prompt_keys: Vec<String>,
    },
    FixtureConditionValuesUsedUp {
        query: String,
        listed: usize,
    },
    FixtureChoicesUsedUp {
        key: String,
        listed: usize,
    },
    FixtureReplyNotOffered {
        prompt: PromptDetails,
        reply: String,
        offered_at: Option<LineDetails>,
    },
    FixtureReplyUnavailable {
        prompt: PromptDetails,
        reply: String,
    },
    FixtureRepliesUsedUp {
        prompt: PromptDetails,
        listed: usize,
    },
    FixtureRepliesLeftOver {
        replies: Vec<String>,
    },
    BlockingEffect {
        effect: String,
    },
    Locale {
        field: &'static str,
        locale: String,
    },
    CatalogSpec {
        spec: String,
    },
    Watch {
        kind: &'static str,
    },
    WatchTarget {
        kind: &'static str,
        target: String,
    },
}

#[derive(Serialize)]
pub(crate) struct LineDetails {
    pub(crate) file: String,
    pub(crate) line: u32,
}

impl From<&SourceSpan> for LineDetails {
    fn from(span: &SourceSpan) -> Self {
        Self {
            file: span.file.clone(),
            line: span.start.line(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PromptDetails {
    #[serde(flatten)]
    pub(crate) at: LineDetails,
    pub(crate) choices: Vec<String>,
}

impl From<&PromptSite> for PromptDetails {
    fn from(prompt: &PromptSite) -> Self {
        Self {
            at: LineDetails::from(&prompt.location),
            choices: ids(&prompt.choices),
        }
    }
}

pub(crate) fn ids(choices: &[ChoiceId]) -> Vec<String> {
    choices
        .iter()
        .map(|choice| choice.as_str().to_owned())
        .collect()
}

#[derive(Serialize)]
pub(crate) struct StructuredError {
    pub(crate) category: ErrorCategory,
    pub(crate) code: ErrorCode,
    pub(crate) operation: ErrorOperation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) path: Option<crate::schema_inspection::MachinePathProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) related_path: Option<crate::schema_inspection::MachinePathProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) details: Option<ErrorDetails>,
}
