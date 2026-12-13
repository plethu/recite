//! Frontend suites over the shared `recite_writer_app::workspaces::tools::settings::tests` fixtures.
use super::super::*;
pub(crate) use crate::tests::support;
pub(crate) use recite_writer_app::workspaces::tools::settings::tests::fixture;
pub(crate) use recite_writer_app::workspaces::tools::settings::tests::*;
use recite_writer_session::project::settings::SettingsAction;
#[path = "visual/tests.rs"]
mod visual;
#[path = "workflow/tests.rs"]
mod workflow;
