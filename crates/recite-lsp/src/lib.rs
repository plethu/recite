//! Language server scaffolding for Recite source files.
//!
//! This crate exposes the stdio entry point used by the `recite-lsp` binary and
//! keeps protocol handling separate from parser/compiler diagnostics. Editor
//! integrations normally launch the binary; tests and embedding hosts may call
//! `run_stdio` directly. A host without threads or processes, such as a
//! browser worker, builds without default features and drives a [`Session`]
//! one message at a time.
//!
//! The LSP projects syntax and schema-loading diagnostics into editor-facing
//! notifications and reuses compiler validation for schema-backed semantic
//! diagnostics. This crate projects language semantics into editor features; it
//! does not own those semantics.
//!
//! # Example
//!
//! ```no_run
//! fn main() -> Result<(), recite_lsp::ServerError> {
//!     recite_lsp::run_stdio()
//! }
//! ```

#[cfg(feature = "bench-support")]
#[doc(hidden)]
pub mod bench_support;
mod capabilities;
mod diagnostics;
mod documents;
mod edit_projection;
pub(crate) mod features;
#[cfg(feature = "stdio")]
mod launcher;
mod paths;
mod position;
mod protocol;
#[cfg(feature = "stdio")]
mod server;
mod session;
mod summary;
mod workspace;

#[cfg(feature = "stdio")]
pub use launcher::run_stdio_cli;
#[cfg(feature = "stdio")]
pub use server::{ServerError, run_stdio, run_stdio_with_catalog, run_stdio_with_locale};
pub use session::{Session, SessionError};

#[cfg(test)]
mod tests;
