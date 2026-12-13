//! Frontend suites over the shared `recite_writer_app::map::tests` fixtures.
use super::*;
use crate::Writer;
pub(crate) use crate::tests::support;
use kurbo::Point;
pub(crate) use recite_writer_app::map::tests::*;
use std::sync::Arc;
#[path = "bounds/tests.rs"]
mod bounds;
#[path = "native/tests.rs"]
mod native;
#[path = "overview/tests.rs"]
mod overview;
#[path = "panning/tests.rs"]
mod panning;
#[path = "visual/tests.rs"]
mod visual;
#[path = "workflow/tests.rs"]
mod workflow;
