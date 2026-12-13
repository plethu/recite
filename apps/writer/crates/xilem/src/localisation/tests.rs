//! Frontend suites over the shared `recite_writer_app::localisation::tests` fixtures.
use super::*;
pub(crate) use crate::tests::support;
use crate::{Phase, Writer};
pub(crate) use recite_writer_app::localisation::tests::*;
use recite_writer_session::localisation::catalogue::{Catalogue, ExternalDecision};
#[path = "source_views/tests.rs"]
mod source_views;
#[path = "visual/tests.rs"]
mod visual;
#[path = "workflow/tests.rs"]
mod workflow;
