use crate::DialogueError;

use super::{DialogueSchemaFingerprintSnapshot, DialogueSessionSnapshotConversionError};

/// Failure to save, restore or resume a session snapshot.
///
/// Save-format failures have their own variants. Failures the runtime also
/// reports for live sessions, such as a snapshot for a different asset or a
/// malformed compiled asset, keep their [`DialogueError`] in
/// [`Self::Runtime`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum DialogueSessionSnapshotError {
    #[error("unsupported session snapshot format {snapshot_format_version}")]
    UnsupportedFormat { snapshot_format_version: u16 },
    #[error("failed to encode session snapshot: {reason}")]
    EncodeFailed { reason: String },
    #[error("failed to decode session snapshot: {reason}")]
    DecodeFailed { reason: String },
    #[error(
        "session for asset `{asset_id}` has schema fingerprint {expected_schema_fingerprint:?}, but the provided asset has {actual_schema_fingerprint:?}"
    )]
    SchemaMismatch {
        asset_id: String,
        expected_schema_fingerprint: DialogueSchemaFingerprintSnapshot,
        actual_schema_fingerprint: DialogueSchemaFingerprintSnapshot,
    },
    #[error("invalid session snapshot: {reason}")]
    Invalid {
        reason: String,
        #[source]
        source: Option<Box<DialogueSessionSnapshotConversionError>>,
    },
    #[error(transparent)]
    Runtime(#[from] DialogueError),
}
