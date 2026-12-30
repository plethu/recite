//! Engine-neutral compiled assets, deterministic session driving, and catalogue lookup.
//!
//! Every engine companion builds on this crate, and a new one keeps the rules the conformance
//! fixtures cannot see. One owner holds at most one active session; starting a second returns an
//! error rather than replacing the first, and an active session keeps the asset revision it started
//! with until the host reloads it. The dialogue locale is explicit, project-configured or absent
//! (source text), never derived from the OS, editor or engine. Grammatical variants are chosen by
//! the caller, never inferred. Locale, catalogues, variants and interpolation values are host inputs
//! re-supplied on restore, not save data, and the game decides whether a restored blocking effect is
//! replayed.

mod asset;
mod catalog;
mod driver;
mod error;
pub mod host_output;
pub mod resume_names;
pub mod scrollback;

pub use asset::LoadedDialogue;
pub use catalog::ReciteDialogueCatalog;
pub use driver::{
    DriverError, PreparedRestore, ReloadFallback, ReloadOutcome, ReloadRequest, RestoreOutcome,
    SessionDriver, StartRequest,
};
pub use error::{AdapterError, AdapterErrorKind, AdapterResult};
