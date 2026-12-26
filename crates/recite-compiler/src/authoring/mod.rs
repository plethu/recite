mod build;
mod catalog_summary;
mod changes;
mod coverage;
mod edit;
mod engine;
mod fixture;
mod input;
mod input_state;
mod query;
mod recording;
mod schema_summary;
mod script;
mod snapshot;
mod state;
mod summary;
mod translation;

pub use build::{
    AffectedInput, AffectedInputReason, BuildAuthority, BuildAuthorityError, BuildAuthorityFence,
    BuildCancellation, BuildCandidate, BuildCheck, BuildCheckError, BuildControl, BuildCoordinator,
    BuildEngine, BuildEventKind, BuildFailure, BuildFailureReason, BuildFingerprintSet,
    BuildGeneration, BuildGenerationError, BuildInput, BuildInputAuthority, BuildInputFingerprint,
    BuildInputKind, BuildInputPayload, BuildInputPolicy, BuildLifecycle, BuildPhase,
    BuildPreparedHandle, BuildPublishPermit, BuildPublisher, BuildRequest, BuildRequestError,
    BuildRequestIdentity, BuildResult, BuildResultFailure, BuildRunError, BuildState,
    BuildStatusProjection, BuildTarget, BuildTargetError, BuildTelemetry, BuildTerminalStatus,
    BuildTransition, BuildTransitionError, FreshnessAssessment, FreshnessFailureReason,
    FreshnessFinalization, FreshnessStatus, PreparedPublishIdentity, PublishAbortReason,
    PublishFailure, PublishFailureReason, PublishNotAttemptedReason, PublishOutcome,
    PublishOutcomeError, PublishRefusal, RecoveryNeeded, RestartGuidance, StaleReason,
};
pub use catalog_summary::{
    CatalogCoverage, CatalogCoverageSummary, CatalogEntryKey, CatalogEntryResolution,
    CatalogEntryStatus, CatalogFallbackCandidate, CatalogIdentity, CatalogInput, CatalogMatch,
    CatalogRecordStatus, CatalogResolution, CatalogResolutionPolicy, CatalogSummary,
    CatalogSummaryError, CatalogVariant, TranslationStatus,
};
pub use changes::{Changes, DialogueChanges};
pub use coverage::{
    ArmKey, COVERAGE_REPORT_VERSION, CatalogueIdentity, CoverageCounts, CoverageError,
    CoverageIdentity, CoverageItem, CoverageKind, CoverageReport, CoverageScope, CoverageState,
    CoverageUnit, DialoguePaths, FixtureIdentity, FixtureRun, Observation, PlayAnswer, PlayLeg,
    PromptSite, Reached, ReplyFailure, RunFailure, RunOutcome, SceneFinding, ScenePaths, ScenePlay,
    UnmetReason, UnmetRequirement, coverage_report, quoted, reached,
};
pub use edit::{
    ArgumentNamesUpgrade, AuthoringEditError, AuthoringEditOperation, AuthoringEditPlan, BlockFile,
    BlockFileKind, BlockFileRefusal, BlockFileRename, EditPrecondition, HeldStatement, HoldReason,
    InputDeclaration, InputsUpgrade, MigrationOutcome, ProjectMigration, ProjectTexts,
    ProjectUpgrade, ProjectUpgradeError, SourceEdit, SourceFingerprint, SourceRange,
    StableIdOccurrence, StableIdRefusal, StableIdTarget, UpgradeSchema, UpgradeSchemaAccess,
    upgrade_project,
};
pub use fixture::{FixtureChecker, FixtureSource, OfferedChoice, WrittenId};
pub use input::{AuthoringRequest, DocumentVersion, OpenDocument, SavedDocument};
pub use query::{
    BlockTarget, ClauseKind, CompletionCandidate, CompletionCandidateDetail,
    CompletionCandidateKind, CompletionItem, CompletionSite, CompletionSiteKind, EditorHint,
    Highlight, HighlightKind, HoverInfo, MetadataValueDetail, NavigationResult, QueryClass,
    QueryResult, QueryUnavailableReason, SemanticFact, SemanticSymbolKind, SymbolIdentity,
    SymbolKind, SymbolLocation, SymbolQueryOptions, SymbolRole,
};
pub use recording::{
    ImportPlan, ImportRefusal, RecordingEntry, RecordingItem, RecordingState, RowRefusal,
    carry_recording_revisions, handoff_rows, plan_import, recording_items, recording_report,
};
pub use schema_summary::{
    AuthoringSchemaSummary, AvailabilityReasonSummary, ConditionSummary, EffectSummary,
    FreshnessSnapshotSide, InputSummary, MarkupSummary, MetadataDomainSummary, MetadataKeySummary,
    PresentationProjectorSummary, ProducerActionDescriptor, ProducerActionEvidence,
    ProducerActionEvidenceError, ProducerActionOperation, ProducerActionOutputEvidence,
    ProducerActionRequest, ProducerActionRequestError, ProducerActionRequestIdentity,
    ProducerActionResult, ProducerActionResultError, ProducerActionResultOutcome,
    ProducerActionStatus, ProducerCapabilityStatus, ProducerFailureEvidence,
    ProducerFingerprintScopes, ProducerFingerprintScopesError, ProducerLaunchSnapshot,
    ProducerLaunchSnapshotError, ProducerMetadataSummary, ProducerRetryGuidance,
    ProjectionQueryFunctionSummary, RegistrySummary, SchemaAction, SchemaCapability,
    SchemaCapabilityUnavailableReason, SchemaDeclarationProvenance, SchemaDeclarationSummary,
    SchemaFingerprintSummary, SchemaFreshness, SchemaFreshnessEvidence,
    SchemaFreshnessSnapshotIdentity, SchemaFreshnessUnavailableReason, SchemaOwnership,
    SchemaSourceSummary, SchemaSummary, SchemaSummaryBuildError, SchemaSummaryEvidence,
    SchemaSummaryEvidenceBuilder, SchemaSummaryEvidenceError, SchemaTypeSummary, SpeakerSummary,
};
pub use script::{
    READ_ALOUD_WORDS_PER_MINUTE, Script, ScriptArm, ScriptBlock, ScriptChoice, ScriptEntry,
    ScriptLine, ScriptLocation, ScriptSources, ScriptSpeaker, ScriptStats, ScriptTarget,
    SpeakerWords, Stretch, WordCount, Wording, WordingLanguage, script,
};
pub use snapshot::{
    AnalysisDelta, AuthoringSnapshot, CatalogSnapshot, DiagnosticCollection, DiagnosticIter,
    DocumentDelta, DocumentLayer, DocumentMetadata, DocumentSnapshot, EditSource,
};
pub use state::{AuthoringError, AuthoringKernel, SnapshotGeneration};
pub use summary::{
    AuthoringSummary, BlockDefinitionSummary, BlockReferenceSummary, FunctionReferenceKind,
    FunctionReferenceSummary, MetadataScalar, MetadataSummary, MetadataValue, MetadataValueKind,
    StableIdKind, StableIdSummary,
};

pub use crate::control::{
    CancellationToken, FanOut, Interrupted, WorkControl, map_in_order, map_in_order_with,
};

pub use query::AuthoringQuery;
pub use translation::{TranslationCatalog, untranslated_blocks};
