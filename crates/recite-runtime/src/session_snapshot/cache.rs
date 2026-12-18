//! What saving or resuming at many points of one asset would otherwise derive again each time.

use recite_core::compiled::{BlockIndex, CompiledDialogue};

use crate::DialogueError;
use crate::anchor::{BlockDigests, DigestCache};
use crate::traversal::AssetView;

use super::{DialogueSessionSourceSnapshot, source_snapshot};

/// One asset's sources in snapshot form and its block digests, each derived on first use. A
/// cache serves a single asset.
#[derive(Default)]
pub(crate) struct SnapshotCache {
    sources: Option<Vec<DialogueSessionSourceSnapshot>>,
    digests: DigestCache,
}

impl SnapshotCache {
    pub(crate) fn sources(&mut self, asset: &CompiledDialogue) -> &[DialogueSessionSourceSnapshot] {
        self.sources
            .get_or_insert_with(|| asset.sources.iter().map(source_snapshot).collect())
    }

    pub(crate) fn digests(
        &mut self,
        asset: AssetView<'_>,
        index: BlockIndex,
    ) -> Result<BlockDigests, DialogueError> {
        self.digests.get(asset, index)
    }
}
