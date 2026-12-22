//! Runtime fixtures: the condition values and choices a game would supply, written down so a scene
//! can run without one.
//!
//! A fixture lists a value for each condition query, the replies to give in the order the scene is
//! played, and whether blocking effects are acknowledged. [`drive`] runs a preview session to its end with them
//! and reports each event to a [`FixtureObserver`]; a query or prompt the fixture leaves out ends
//! the run, because a guessed value would make a trace or coverage claim the fixture never made.

mod answers;
mod condition;
mod coverage;
mod document;
mod drive;
mod error;
mod fixture;
mod prompt;
mod query;
mod replay;
mod reply;
mod starter;
mod take;
mod turns;

pub use answers::Answers;
pub use coverage::observe_coverage;
pub use document::FixtureDocument;
pub use drive::{
    DialogueTraversalPreview, DriveError, FixtureObserver, RunEnd, drive, open_session,
};
pub use error::{FixtureError, FixtureLoadError};
pub use fixture::{RuntimeFixture, load_fixture, load_identified_fixture};
pub use prompt::PromptCardinality;
pub use query::{condition_query, format_argument, format_condition_query};
pub use replay::{PlayedReplies, played_replies};
pub use starter::{StarterFixture, starter_fixtures};
pub use take::Take;
