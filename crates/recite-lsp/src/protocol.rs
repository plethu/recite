//! Protocol handling shared by the stdio server and the in-process session: editor text, document
//! updates, queries and the diagnostics they publish.
mod analysis;
mod query;
mod text_sync;
mod updates;

pub(crate) use analysis::{AnalysisError, apply, publication, remember_uri, startup_uris};
#[cfg(feature = "stdio")]
pub(crate) use query::QueryFailure;
pub(crate) use query::{Query, SHUTTING_DOWN, response};
pub(crate) use text_sync::Documents;
pub(crate) use updates::Update;
