//! Captured preview inputs and their freshness, independent of native widgets.
mod provenance;
pub use provenance::{capture_provenance, catalogue_stale};

mod inputs;
pub use inputs::{Inputs, parse_value, value_kind};

mod request;
pub use request::Request;

pub mod trace;
