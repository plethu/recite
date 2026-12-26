//! Source-preserving authoring sessions for the native Recite writer.
//! Parsing, validation, IDs, compilation, and preview use the real Recite crates.

pub use recite_compiler::authoring::DocumentVersion;

mod coverage;
mod document;
mod draft_snapshot;
mod edit_error;
mod edits;
mod examples;
mod flow;
mod preview;
mod projection;
mod recovery;
mod script;
mod structure;
mod workbench;

pub use coverage::{
    CoverageFailure, CoverageRequest, FixtureCoverage, FixtureProblem, Gap, Inside, ProjectFixture,
};
pub use document::{
    AnalysisStamp, CompletionSnapshot, DiagnosticSnapshot, Document, EditOperation,
    PreparedPreview, PreviewRequest, ProjectContext,
};
pub use draft_snapshot::DraftSnapshot;
pub use edit_error::EditError;
pub use examples::{WRITER_EXAMPLES, WriterExample};
pub use flow::{SceneLink, scene_endings, scene_links};
pub use preview::{
    CatalogueRevision, OfferedChoice, Preview, PreviewCatalogue, PreviewError, PreviewPage,
    PreviewProvenance, PreviewSetup, PreviewTurn, RecordedRun,
};
pub use projection::{Passage, PassageContent, PassageKind};
pub use recovery::RecoveredDraft;
pub use script::{EffectEntry, ScriptBlock, ScriptEntry};
pub use workbench::{
    ContextRefreshRequest, EditRequest, FrozenWorkbench, NavigationRequest, NavigationStamp,
    PreparedContextRefresh, PreparedEdit, PreparedNavigation, PreparedSourceRepair,
    PreparedSourceReplacement, PreparedStructuralEdit, RouteOwner, SourceRepairRequest,
    SourceReplacementRequest, SourceValidation, StructuralCommand, StructuralRequest, View,
    Workbench, WorkbenchError,
};

pub const FIXTURE: &str =
    include_str!("../../../../../fixtures/recite/valid/gui_bakeoff/crossroads.recite");
pub const DOCUMENT_NAME: &str = "crossroads.recite";

mod history;
mod projection_cache;
pub use projection_cache::{PreparedProjection, ProjectionRequest};

mod search;
pub use search::{
    SearchHit, SearchIndex, SearchQuery, SearchResults, SpeakerMatch, passage_excerpt,
};

mod speakers;
pub use speakers::SpeakerNames;

mod type_names;
pub use type_names::{input_type_name, type_name};

#[cfg(feature = "benchmarks")]
pub mod workload;

pub use recite_runtime::{ConditionExpectedType, ConditionValue, EffectAck};

mod completion;
pub use completion::SourceCompletions;

mod rules;
pub use rules::{
    ConditionPath, EffectIndex, ReplyRules, ReplyRulesRequest, RuleArgument, RuleEffect,
    RuleExpression,
};

mod rename;
pub use rename::{ProjectRename, RenameChange};
