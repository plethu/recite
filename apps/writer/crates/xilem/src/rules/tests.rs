//! Frontend suites over the shared `recite_writer_app::rules::tests` fixtures.
use super::*;
use crate::Writer;
pub(crate) use crate::tests::support;
pub(crate) use recite_writer_app::rules::tests::*;
#[path = "bounds/tests.rs"]
mod bounds;
#[path = "visual/tests.rs"]
mod visual;
