use recite_core::{BlockId, DocumentKey, StableId};

use super::range::SourceRange;

/// The compiler-owned reason/provenance for a source edit plan.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum AuthoringEditOperation {
    StableIdInsertion,
    /// The header and every catalogue context keyed on `from` move to `to`.
    RenameStableId {
        from: StableId,
        to: StableId,
    },
    /// One header of a duplicated ID moves to `to`; catalogues stay with the
    /// remaining header.
    ReassignDuplicateStableId {
        from: StableId,
        to: StableId,
    },
    RenameBlock {
        from: BlockId,
        to: BlockId,
    },
    CreateBlockStub {
        source: DocumentKey,
        reference: SourceRange,
        target: DocumentKey,
        block: BlockId,
    },
    /// Dialogue typed on a header at `line` moves to the first body line under it.
    MoveHeaderProse {
        document: DocumentKey,
        line: u32,
    },
    /// Every `bind=` line and choice that can move reads the game's inputs instead.
    UpgradeInputs,
    /// Every call that gives two values of one type by position names them.
    NameArguments,
    /// A misspelt name at `line` becomes the diagnostic's suggested `replacement`.
    ApplySuggestion {
        document: DocumentKey,
        line: u32,
        replacement: String,
    },
}
