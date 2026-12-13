//! Frontend suites over the shared `recite_writer_app::workspaces::tools::tests` fixtures.
use super::super::Writer;
pub(crate) use crate::tests::support;
pub(crate) use recite_writer_app::workspaces::tools::tests::*;
#[path = "visual/tests.rs"]
mod visual;
