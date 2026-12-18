//! Runtime fixtures: the answers a game would give, written down so a scene can run without one.
//!
//! A fixture answers condition queries, picks choices at prompts and acknowledges blocking
//! effects. [`drive`] runs a preview session to its end with those answers and reports each event
//! to a [`FixtureObserver`]; a question the fixture does not answer ends the run, because a
//! guessed answer would make a trace or coverage claim the fixture never made.

mod condition;
mod coverage;
mod drive;
mod error;
mod fixture;
mod prompt;
mod query;
mod turns;

pub use coverage::observe_coverage;
pub use drive::{
    DialogueTraversalPreview, DriveError, FixtureObserver, RunEnd, drive, open_session,
};
pub use error::{FixtureError, FixtureLoadError};
pub use fixture::{RuntimeFixture, load_fixture, load_identified_fixture};
pub use prompt::PromptCardinality;
pub use query::{condition_query, format_argument, format_condition_query};
