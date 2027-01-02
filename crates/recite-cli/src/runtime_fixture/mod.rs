mod fixture;
mod inputs;
mod metrics;
mod preview_driver;
mod projection;
mod trace;
mod transcript;

pub(crate) use trace::TraceDocument;

pub(crate) use fixture::{dialogue_preview_from_fixture, materialize_fixture_dialogue};
pub(crate) use inputs::{RuntimeInputs, recording_hint};
pub(crate) use preview_driver::trace_document;
pub(crate) use preview_driver::{RuntimeFixtureOptions, execute_runtime_fixture};
