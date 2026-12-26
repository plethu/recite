mod argument_names;
mod block_files;
mod error;
mod fingerprint;
mod helpers;
mod inputs_upgrade;
mod migration;
mod operation;
mod plan;
mod plan_header_prose;
mod plan_rename;
mod plan_stable_id_rename;
mod plan_stable_ids;
mod plan_stable_ids_scope;
mod plan_stub;
mod plan_suggestion;
mod precondition;
mod range;
mod stable_id_target;
mod stable_selection;
mod types;
mod validate;

mod synchronous;
pub use argument_names::ArgumentNamesUpgrade;
pub use block_files::{BlockFile, BlockFileKind, BlockFileRefusal, BlockFileRename};
pub use inputs_upgrade::{
    HeldStatement, HoldReason, InputDeclaration, InputsUpgrade, UpgradeSchemaAccess,
};
pub use migration::{
    MigrationOutcome, ProjectMigration, ProjectTexts, ProjectUpgrade, ProjectUpgradeError,
    UpgradeSchema, upgrade_project,
};
pub use stable_id_target::{StableIdOccurrence, StableIdTarget};
pub use types::{
    AuthoringEditError, AuthoringEditOperation, AuthoringEditPlan, EditPrecondition, SourceEdit,
    SourceFingerprint, SourceRange, StableIdRefusal,
};
