mod fixture;
mod inputs;
mod metrics;
mod preview_driver;
mod projection;
mod trace;
mod transcript;

pub(crate) use trace::TraceDocument;

pub(crate) use fixture::{dialogue_preview_from_fixture, load_compiled_asset};
pub(crate) use inputs::{RuntimeInputs, recording_hint};
pub(crate) use preview_driver::trace_document;
pub(crate) use preview_driver::{RuntimeFixtureOptions, execute_runtime_fixture};
