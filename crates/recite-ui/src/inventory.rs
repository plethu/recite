use std::fmt;

use recite_core::DiagnosticPresentationId;

/// Stable string-backed identity for a shared UI resource.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
pub struct ResourceId(String);

impl ResourceId {
    pub fn new(value: impl Into<String>) -> Result<Self, ResourceIdError> {
        let value = value.into();
        if value.is_empty()
            || !value.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
            })
        {
            return Err(ResourceIdError(value));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Diagnostic presentation IDs are lowercase ASCII words, digits and single
/// hyphens, a subset of the resource ID grammar, so every one is a resource ID.
impl From<&DiagnosticPresentationId> for ResourceId {
    fn from(id: &DiagnosticPresentationId) -> Self {
        Self(id.as_str().to_owned())
    }
}

impl fmt::Display for ResourceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceIdError(pub(crate) String);

impl fmt::Display for ResourceIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid resource ID `{}`", self.0)
    }
}

impl std::error::Error for ResourceIdError {}

mod message_ids;

pub use message_ids::MsgId;

pub const ALL_MESSAGE_IDS: &[MsgId] = MsgId::ALL;
pub const MESSAGE_COUNT: usize = MsgId::ALL.len();
