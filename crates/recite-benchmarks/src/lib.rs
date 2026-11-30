//! Shared support for Recite Criterion benchmark targets.
//!
//! Internal to Recite: published only for `recite bench`, with no API stability promise.
//!
//! This crate contains reusable loaders, fixture drivers, and scale
//! selection helpers for the workspace benchmark targets. It is documented so
//! maintainers can extend the benchmark suite without duplicating compiler and
//! runtime setup code.
//!
//! Local benchmark runs default to the small local scales. Heavier scales should
//! be selected explicitly with `RECITE_BENCH_SCALES`.
//!
//! # Example
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use std::str::FromStr;
//!
//! use recite_benchmarks::BenchmarkScale;
//!
//! let scale = BenchmarkScale::from_str("tiny")?;
//! assert_eq!(scale.as_str(), "tiny");
//! assert!(BenchmarkScale::DEFAULT.contains(&BenchmarkScale::Tiny));
//! # Ok(())
//! # }
//! ```

pub mod catalog;
pub mod compiler;
pub mod fixture_context;
pub mod id_metrics;
pub mod lsp;
pub mod memory_profiles;
pub mod preview;
mod preview_driver;
mod preview_evidence;
mod preview_hash;
mod preview_hash_dialogue;
mod preview_hash_dialogue_errors;
mod preview_hash_errors;
mod preview_hash_plural;
mod preview_hash_primitives;
mod preview_hash_runtime;
mod preview_retention;
mod preview_shape;
pub mod project;
pub mod report;
pub mod runtime;
pub mod runtime_allocations;
pub mod scale;

#[cfg(test)]
mod tests;

pub use scale::{BenchmarkFixture, BenchmarkScale};

#[derive(Debug, thiserror::Error)]
pub enum BenchmarkError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Fixture(#[from] recite_fixturegen::FixtureError),
    #[error(transparent)]
    Core(#[from] recite_core::CoreValueError),
    #[error(transparent)]
    CompiledValue(#[from] recite_core::compiled::CompiledValueError),
    #[error(transparent)]
    Compile(#[from] recite_compiler::compile::CompileError),
    #[error(transparent)]
    Runtime(#[from] recite_runtime::DialogueError),
    #[error(transparent)]
    SessionSnapshot(#[from] recite_runtime::snapshot::DialogueSessionSnapshotError),
    #[error(transparent)]
    Toml(#[from] toml::de::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub type BenchmarkResult<T> = Result<T, BenchmarkError>;

pub(crate) fn error(message: impl Into<String>) -> BenchmarkError {
    BenchmarkError::Message(message.into())
}
