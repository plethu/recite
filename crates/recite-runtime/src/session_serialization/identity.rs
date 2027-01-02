use recite_core::compiled::{ContentFingerprint, DialogueRef};

use crate::session_snapshot::{
    DialogueSessionSnapshot, DialogueSessionSnapshotError, content_fingerprint_snapshot,
    schema_fingerprint_snapshot,
};
use crate::{AssetContentDifference, DialogueError};

pub(super) fn ensure_snapshot_matches_asset(
    asset: DialogueRef<'_>,
    snapshot: &DialogueSessionSnapshot,
) -> Result<ContentFingerprint, DialogueSessionSnapshotError> {
    let header = asset.header();
    let actual_schema_fingerprint = schema_fingerprint_snapshot(header.schema_fingerprint());
    if snapshot.schema_fingerprint != actual_schema_fingerprint {
        return Err(DialogueSessionSnapshotError::SchemaMismatch {
            asset_id: snapshot.asset_id.clone(),
            expected_schema_fingerprint: snapshot.schema_fingerprint.clone(),
            actual_schema_fingerprint,
        });
    }
    if snapshot.asset_id != header.asset_id()
        || snapshot.asset_format_version != header.format_version()
        || snapshot.asset_compiler_compatibility_version != header.compiler_compatibility_version()
    {
        return Err(DialogueError::AssetMismatch {
            expected_asset_id: snapshot.asset_id.clone(),
            actual_asset_id: header.asset_id().to_owned(),
            expected_format_version: snapshot.asset_format_version,
            actual_format_version: header.format_version(),
            expected_compiler_compatibility_version: snapshot.asset_compiler_compatibility_version,
            actual_compiler_compatibility_version: header.compiler_compatibility_version(),
        }
        .into());
    }
    if snapshot.compiler_version != header.compiler_version() {
        return asset_content_mismatch(snapshot, AssetContentDifference::CompilerVersion);
    }
    if snapshot.source_map_id != header.source_map_id() {
        return asset_content_mismatch(snapshot, AssetContentDifference::SourceMap);
    }
    if !sources_match(asset, snapshot)? {
        return asset_content_mismatch(snapshot, AssetContentDifference::SourceFingerprints);
    }
    let actual_compiled_payload_fingerprint =
        asset.content_fingerprint().cloned().map_err(|error| {
            DialogueError::MalformedCompiledAsset {
                reason: error.to_string(),
            }
        })?;
    if snapshot.compiled_payload_fingerprint
        != content_fingerprint_snapshot(&actual_compiled_payload_fingerprint)
    {
        return asset_content_mismatch(snapshot, AssetContentDifference::CompiledPayload);
    }

    Ok(actual_compiled_payload_fingerprint)
}

fn sources_match(
    asset: DialogueRef<'_>,
    snapshot: &DialogueSessionSnapshot,
) -> Result<bool, DialogueError> {
    let sources = asset.sources();
    if sources.len() != snapshot.sources.len() {
        return Ok(false);
    }
    for (source, saved) in sources.iter().zip(&snapshot.sources) {
        let source = source?;
        if source.path != saved.path
            || source.algorithm != saved.fingerprint.algorithm
            || source.digest != saved.fingerprint.digest
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn asset_content_mismatch<T>(
    snapshot: &DialogueSessionSnapshot,
    difference: AssetContentDifference,
) -> Result<T, DialogueSessionSnapshotError> {
    Err(DialogueError::AssetContentMismatch {
        asset_id: snapshot.asset_id.clone(),
        difference,
    }
    .into())
}
