//! Saved-project builds shared by CLI watch, Writer and the language server.

mod assets;
mod commit;
mod deprecated;
mod engine;
pub mod git;
mod preparation;
mod publisher;
mod recovery;
mod request;
pub mod save_impact;
mod sources;
mod staging;
mod target_identity;
mod targets;

pub use assets::{
    AssetError, Baseline, DialogueBuild, PreparedDialogue, RejectedBuild, build_dialogue,
    dialogue_at_revision, load_baseline_dialogue, load_dialogue, materialize_compiled_asset,
};
pub use deprecated::*;
pub use engine::ProjectBuildEngine;
pub use preparation::{classify_discovery_error, prepare_discovered};
pub use publisher::{ProjectBuildPublisher, ProjectPreparedBuild};
pub use recovery::{
    ProjectBuildPublisherError, ProjectBuildRecovery, ProjectBuildRecoveryDetail,
    ProjectBuildRecoveryIoKind, ProjectBuildRecoveryReason,
};
pub use request::{
    ProjectBuildPreparation, ProjectBuildPreparationError, ProjectBuildRequest, ProjectBuildTarget,
};
pub use sources::check_sources;
pub use targets::{TargetMapError, TargetPathError};

const PROJECT_MANIFEST_FILE: &str = "recite.project.toml";
