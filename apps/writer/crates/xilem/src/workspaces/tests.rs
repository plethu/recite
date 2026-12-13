//! Frontend suites over the shared `recite_writer_app::workspaces::tests` fixtures.
use super::*;
use crate::Writer;
pub(crate) use crate::tests::support;
pub(crate) use recite_writer_app::workspaces::tests::*;
#[path = "builds/tests.rs"]
mod builds;
#[path = "visual/tests.rs"]
mod visual;
