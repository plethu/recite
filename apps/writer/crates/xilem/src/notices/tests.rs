//! Frontend suites over the shared `recite_writer_app::notices::tests` fixtures.
use super::*;
use crate::Writer;
pub(crate) use crate::tests::support;
pub(crate) use recite_writer_app::notices::tests::*;
#[path = "catalogue/tests.rs"]
mod catalogue;
#[path = "visual/tests.rs"]
mod visual;
