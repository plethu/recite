use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::freshness as freshness_contracts;
use recite_core::diagnostic_contracts::project as project_contracts;
use recite_core::{
    Diagnostic, SourceSpan,
    compiled::{
        COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0, FlatAssetError,
    },
};

pub(super) fn asset_decode_diagnostic(
    error: &FlatAssetError,
    scene_id: &str,
    asset_name: &str,
    asset_span: SourceSpan,
) -> Diagnostic {
    match error {
        FlatAssetError::UnsupportedLogicalVersion { format, compatibility }
            if *format == u32::from(COMPILED_ASSET_FORMAT_VERSION_V0)
                && *compatibility != u32::from(COMPILER_COMPATIBILITY_VERSION_V0) =>
        {
            freshness_contracts::STALE_COMPILER.error(
                format!(
                    "compiled asset '{asset_name}' uses compiler compatibility version {compatibility}, expected {COMPILER_COMPATIBILITY_VERSION_V0}"
                ),
                asset_span,
                arguments::AssetVersionExpected {
                    asset: asset_name.to_owned(),
                    version: *compatibility,
                    expected: u32::from(COMPILER_COMPATIBILITY_VERSION_V0),
                },
            )
        }
        FlatAssetError::UnsupportedEnvelopeVersion(format_version)
        | FlatAssetError::UnsupportedLogicalVersion { format: format_version, .. } => {
            project_contracts::UNSUPPORTED_ASSET_VERSION.error(
                format!(
                    "compiled asset '{asset_name}' uses unsupported format version {format_version}"
                ),
                asset_span,
                arguments::AssetVersion {
                    asset: asset_name.to_owned(),
                    version: *format_version,
                },
            )
        }
        error => project_contracts::MALFORMED_COMPILED_ASSET.error(
            format!(
                "scene '{scene_id}' references malformed compiled asset '{asset_name}': {error}"
            ),
            asset_span,
            arguments::SceneIdAssetDetail {
                scene_id: scene_id.to_owned(),
                asset: asset_name.to_owned(),
                detail: error.to_string(),
            },
        ),
    }
}
