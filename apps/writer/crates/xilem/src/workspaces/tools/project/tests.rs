//! Frontend suites over the shared `recite_writer_app::workspaces::tools::project::tests` fixtures.
use super::super::*;
pub(crate) use crate::tests::support;
use crate::workspaces::external::Resolved;
use recite_compiler::authoring::WorkControl;
pub(crate) use recite_writer_app::workspaces::tools::project::tests::fixture;
pub(crate) use recite_writer_app::workspaces::tools::project::tests::*;
#[path = "external/tests.rs"]
mod external;
#[path = "visual/tests.rs"]
mod visual;
