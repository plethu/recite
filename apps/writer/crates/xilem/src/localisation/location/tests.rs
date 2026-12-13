//! Frontend suites over the shared `recite_writer_app::localisation::location::tests` fixtures.
pub(crate) use recite_writer_app::localisation::location::tests::*;
use recite_writer_session::location::{Location, Screen as LinkedScreen};
#[path = "visual/tests.rs"]
mod visual;
