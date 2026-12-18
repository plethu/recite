//! Runtime fixtures: the condition values and choices a game would supply, written down so a scene
//! can run without one.
//!
//! A fixture supplies a value for each condition query, picks a choice at each prompt and
//! acknowledges blocking effects. [`drive`] runs a preview session to its end with them and reports
//! each event to a [`FixtureObserver`]; a query or prompt the fixture leaves out ends the run,
//! because a guessed value would make a trace or coverage claim the fixture never made.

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
