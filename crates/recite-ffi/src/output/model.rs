use std::fmt;

use rmp_serde::encode;

/// Serialization failed while building a host-facing output batch.
///
/// This remains private to the FFI implementation. The C ABI flattens it to
/// the stable dialogue-fault status only after the encoder has returned.
#[derive(Debug)]
pub(crate) struct FfiOutputEncodeError {
    pub(super) source: encode::Error,
}

impl fmt::Display for FfiOutputEncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "failed to encode FFI output batch: {}",
            self.source
        )
    }
}

impl std::error::Error for FfiOutputEncodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}
