//! What a runtime fixture's choice IDs mean to the project's dialogue: whether a run could give
//! them, and the wording that makes a generated ID readable.

mod check;
mod choices;
mod source;

pub use check::FixtureChecker;
pub use choices::OfferedChoice;
pub use source::{FixtureSource, WrittenChoice};
