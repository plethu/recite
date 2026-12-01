//! Saved-project builds shared by CLI watch, Writer and the language server.

mod assets;
mod commit;
mod engine;
pub mod git;
mod preparation;
mod publisher;
mod recovery;
mod request;
mod staging;
mod target_identity;
mod targets;

pub use assets::{
    AssetError, Baseline, CompiledAssets, RejectedBuild, build_discovered, load_assets,
    load_baseline, project_at_revision, read_compiled_asset,
};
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
pub use targets::{TargetMapError, TargetPathError};

const PROJECT_MANIFEST_FILE: &str = "recite.project.toml";
