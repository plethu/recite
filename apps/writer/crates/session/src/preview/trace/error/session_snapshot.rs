use super::{Field, fingerprint, reason_fields, runtime};
use recite_runtime::snapshot::DialogueSessionSnapshotError;

pub(super) fn fields(error: &DialogueSessionSnapshotError) -> Vec<Field<'_>> {
    match error {
        DialogueSessionSnapshotError::Runtime(error) => runtime::fields(error),
        DialogueSessionSnapshotError::SchemaMismatch {
            asset_id,
            expected_schema_fingerprint,
            actual_schema_fingerprint,
        } => {
            let mut fields = vec![
                Field::text("Error", "Schema fingerprint mismatch"),
                Field::text("Asset", asset_id.as_str()),
            ];
            fields.extend(fingerprint::fields(
                expected_schema_fingerprint,
                actual_schema_fingerprint,
            ));
            fields
        }
        DialogueSessionSnapshotError::UnsupportedFormat {
            snapshot_format_version,
        } => vec![
            Field::text("Error", "Unsupported session snapshot format"),
            Field::display("Format version", snapshot_format_version),
        ],
        DialogueSessionSnapshotError::EncodeFailed { reason } => {
            reason_fields("Session snapshot encoding failed", reason)
        }
        DialogueSessionSnapshotError::DecodeFailed { reason } => {
            reason_fields("Session snapshot decoding failed", reason)
        }
        DialogueSessionSnapshotError::Invalid { reason, .. } => {
            reason_fields("Invalid session snapshot", reason)
        }
        _ => vec![Field::text(
            "Error",
            "Unsupported session snapshot error variant",
        )],
    }
}
