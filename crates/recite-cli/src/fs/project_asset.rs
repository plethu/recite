use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::freshness as freshness_contracts;
use recite_core::diagnostic_contracts::project as project_contracts;
use recite_core::{
    Diagnostic, SourceSpan,
    compiled::{
        COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0,
        CompiledAssetDecodeError,
    },
};

pub(super) fn asset_decode_diagnostic(
    error: &CompiledAssetDecodeError,
    scene_id: &str,
    asset_name: &str,
    asset_span: SourceSpan,
) -> Diagnostic {
    match error {
        CompiledAssetDecodeError::UnsupportedFormat {
            format_version,
            compiler_compatibility_version,
        } if *format_version == COMPILED_ASSET_FORMAT_VERSION_V0
            && *compiler_compatibility_version != COMPILER_COMPATIBILITY_VERSION_V0 =>
        {
            freshness_contracts::STALE_COMPILER.error(
                format!(
                    "compiled asset '{}' uses compiler compatibility version {}, expected {}",
                    asset_name, compiler_compatibility_version, COMPILER_COMPATIBILITY_VERSION_V0
                ),
                asset_span,
                arguments::AssetVersionExpected {
                    asset: asset_name.to_owned(),
                    version: *compiler_compatibility_version,
                    expected: COMPILER_COMPATIBILITY_VERSION_V0,
                },
            )
        }
        CompiledAssetDecodeError::UnsupportedFormat { format_version, .. } => {
            project_contracts::UNSUPPORTED_ASSET_VERSION.error(
                format!(
                    "compiled asset '{}' uses unsupported format version {}",
                    asset_name, format_version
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
                "scene '{}' references malformed compiled asset '{}': {error}",
                scene_id, asset_name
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
