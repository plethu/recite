//! Frontend suites over the shared `recite_writer_app::navigation::tests` fixtures.
use super::*;
pub(crate) use recite_writer_app::navigation::tests::*;
use recite_writer_model::{EditOperation, View};
#[path = "repair/tests.rs"]
mod repair;
#[path = "visual/tests.rs"]
mod visual;
