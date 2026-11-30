//! Snapshot failures were `DialogueError` variants before #351 gave them
//! `DialogueSessionSnapshotError`, and an asset content mismatch carried a
//! reason string instead of an `AssetContentDifference`.
use std::path::Path;

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let harness = control.join("crates/recite-benchmarks/src");
    if !harness.join("lib.rs").is_file()
        || control
            .join("crates/recite-runtime/src/session_snapshot/error.rs")
            .is_file()
    {
        return Ok(());
    }
    rewrite_harness(
        &harness.join("lib.rs"),
        &[(
            "#[error(transparent)]\n    SessionSnapshot(#[from] recite_runtime::snapshot::DialogueSessionSnapshotError),\n",
            "// Snapshot operations returned DialogueError before this control.\n",
            1,
        )],
        "benchmark snapshot error",
    )?;
    rewrite_harness(
        &harness.join("preview_hash_errors.rs"),
        &[
            (
                "use crate::preview_hash_dialogue_errors::{hash_dialogue_error, hash_session_snapshot_error};",
                "use crate::preview_hash_dialogue_errors::hash_dialogue_error;",
                1,
            ),
            (
                PREVIEW_SNAPSHOT_ARM,
                "        // Preview restores reported DialogueError before this control.\n",
                1,
            ),
        ],
        "preview snapshot error hash",
    )?;
    rewrite_harness(
        &harness.join("preview_hash_dialogue_errors.rs"),
        &[
            (
                "use recite_runtime::snapshot::DialogueSessionSnapshotError;\n",
                "// Snapshot errors were DialogueError variants before this control.\n",
                1,
            ),
            (ASSET_CONTENT_ARM, HISTORICAL_ARMS, 1),
            (
                SNAPSHOT_ERROR_HASH,
                "// Snapshot errors hash as DialogueError in this control.\n\n",
                1,
            ),
            (
                DIFFERENCE_HASH,
                "// Asset content mismatches carried reason text in this control.\n\n",
                1,
            ),
        ],
        "dialogue snapshot error hash",
    )
}

const PREVIEW_SNAPSHOT_ARM: &str = r#"        PreviewError::SessionSnapshot(error) => {
            tag(hasher, 17);
            hash_session_snapshot_error(hasher, error);
        }
"#;

const ASSET_CONTENT_ARM: &str = r#"        DialogueError::AssetContentMismatch {
            asset_id,
            difference,
        } => {
            tag(hasher, 3);
            hash_text(hasher, asset_id);
            hash_asset_content_difference(hasher, *difference);
        }
"#;

/// The arms this control's `DialogueError` still has, with their tags.
const HISTORICAL_ARMS: &str = r#"        DialogueError::AssetContentMismatch { asset_id, reason } => {
            tag(hasher, 3);
            hash_text(hasher, asset_id);
            hash_text(hasher, reason);
        }
        DialogueError::SchemaMismatch {
            asset_id,
            expected_schema_fingerprint,
            actual_schema_fingerprint,
        } => {
            tag(hasher, 4);
            hash_text(hasher, asset_id);
            hash_schema_fingerprint(hasher, expected_schema_fingerprint);
            hash_schema_fingerprint(hasher, actual_schema_fingerprint);
        }
        DialogueError::UnsupportedSessionSnapshotFormat {
            snapshot_format_version,
        } => {
            tag(hasher, 21);
            hash_u64(hasher, *snapshot_format_version as u64);
        }
        DialogueError::SessionSnapshotEncodeFailed { reason } => {
            tag(hasher, 22);
            hash_text(hasher, reason);
        }
        DialogueError::SessionSnapshotDecodeFailed { reason } => {
            tag(hasher, 23);
            hash_text(hasher, reason);
        }
        DialogueError::InvalidSessionSnapshot { reason, source } => {
            tag(hasher, 24);
            hash_text(hasher, reason);
            if let Some(source) = source {
                tag(hasher, 1);
                hash_snapshot_conversion_error(hasher, source);
            } else {
                tag(hasher, 0);
            }
        }
"#;

const SNAPSHOT_ERROR_HASH: &str = r#"/// Snapshot failures keep the tags they had as `DialogueError` variants, so
/// a runtime failure inside a snapshot operation hashes as before.
pub(super) fn hash_session_snapshot_error(
    hasher: &mut blake3::Hasher,
    error: &DialogueSessionSnapshotError,
) {
    match error {
        DialogueSessionSnapshotError::Runtime(error) => hash_dialogue_error(hasher, error),
        DialogueSessionSnapshotError::SchemaMismatch {
            asset_id,
            expected_schema_fingerprint,
            actual_schema_fingerprint,
        } => {
            tag(hasher, 4);
            hash_text(hasher, asset_id);
            hash_schema_fingerprint(hasher, expected_schema_fingerprint);
            hash_schema_fingerprint(hasher, actual_schema_fingerprint);
        }
        DialogueSessionSnapshotError::UnsupportedFormat {
            snapshot_format_version,
        } => {
            tag(hasher, 21);
            hash_u64(hasher, *snapshot_format_version as u64);
        }
        DialogueSessionSnapshotError::EncodeFailed { reason } => {
            tag(hasher, 22);
            hash_text(hasher, reason);
        }
        DialogueSessionSnapshotError::DecodeFailed { reason } => {
            tag(hasher, 23);
            hash_text(hasher, reason);
        }
        DialogueSessionSnapshotError::Invalid { reason, source } => {
            tag(hasher, 24);
            hash_text(hasher, reason);
            if let Some(source) = source {
                tag(hasher, 1);
                hash_snapshot_conversion_error(hasher, source);
            } else {
                tag(hasher, 0);
            }
        }
        _ => tag(hasher, 255),
    }
}

"#;

const DIFFERENCE_HASH: &str = r#"fn hash_asset_content_difference(
    hasher: &mut blake3::Hasher,
    difference: recite_runtime::AssetContentDifference,
) {
    use recite_runtime::AssetContentDifference;
    tag(
        hasher,
        match difference {
            AssetContentDifference::CompilerVersion => 0,
            AssetContentDifference::SourceMap => 1,
            AssetContentDifference::SchemaFingerprint => 2,
            AssetContentDifference::SourceFingerprints => 3,
            AssetContentDifference::CompiledPayload => 4,
            _ => 255,
        },
    );
}

"#;
