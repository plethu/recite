//! Dialogue output as hosts that read serialized data receive it: the C ABI encodes it as
//! MessagePack and the browser runtime hands it to JavaScript. Tags and field names are a wire
//! format shared by both.
mod convert;
mod model;
mod tagged_value;

pub use model::{HostEffect, HostOutputBatch};
pub use tagged_value::TaggedValue;
