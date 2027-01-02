use recite_core::compiled::DialogueRef;

use crate::session::DialogueSessionOptions;
use crate::{DialogueError, DialogueSession};

use super::AssetView;

pub fn start_scene<'a>(
    asset: impl Into<DialogueRef<'a>>,
    block: Option<&str>,
) -> Result<DialogueSession, DialogueError> {
    start_scene_with_options(asset, block, DialogueSessionOptions::default())
}

/// Start a dialogue session at the compiled default block or an explicit block
/// with explicit runtime options.
pub fn start_scene_with_options<'a>(
    asset: impl Into<DialogueRef<'a>>,
    block: Option<&str>,
    options: DialogueSessionOptions,
) -> Result<DialogueSession, DialogueError> {
    let asset_view = AssetView::new(asset)?;

    let block_index = match block {
        Some(block) => asset_view.lookup_block(block)?,
        None => asset_view.default_block(),
    };
    let compiled_block = asset_view.block_at(block_index)?;
    let asset = asset_view.dialogue();
    let compiled_payload_fingerprint = asset
        .content_fingerprint()
        .cloned()
        .map_err(|error| super::malformed(error.to_string()))?;
    Ok(DialogueSession::new(
        asset.header().to_owned_header()?,
        asset.source_digest(),
        block_index,
        compiled_block.statements,
        compiled_payload_fingerprint,
        options,
    ))
}
