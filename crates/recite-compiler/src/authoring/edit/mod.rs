mod error;
mod fingerprint;
mod helpers;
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
pub use stable_id_target::{StableIdOccurrence, StableIdTarget};
pub use types::{
    AuthoringEditError, AuthoringEditOperation, AuthoringEditPlan, EditPrecondition, SourceEdit,
    SourceFingerprint, SourceRange, StableIdRefusal,
};
