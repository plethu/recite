//! Dialogue output as hosts that read serialized data receive it: the C ABI encodes it as
//! MessagePack and the browser runtime hands it to JavaScript. Tags and field names are a wire
//! format shared by both.

mod calls;
mod convert;
mod model;
mod reload;
mod restore;
mod tagged_value;

pub use calls::HostCalls;
pub use model::{HostEffect, HostOutputBatch};
pub use reload::HostReloadReport;
pub use restore::{HostRestoreFallback, HostRestoreReport};
pub use tagged_value::TaggedValue;
