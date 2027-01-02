//! Borrowed reads over owned and flat compiled dialogue.

use crate::compiled::{
    BlockIndex, CompiledAssetEncodeError, CompiledAssetHeaderView, CompiledDialogue,
    ContentFingerprint, SourceDigest,
};

use super::{FlatDialogue, scene::Scene};

pub(in crate::compiled) use canonical::CanonicalTable;
mod canonical;
mod control;
mod data;
mod rows;
mod sequence;
mod text;

pub use super::{
    argument::ArgumentView,
    availability_reason::{BindingView as ReasonBindingView, ReasonValueView, ReasonView},
    block_speaker::BlockView,
    interpolation::{BindingView as InterpolationBindingView, TextPair},
    scalar::ScalarView,
    scene_header::SchemaFingerprintView,
    source_files::SourceFileView,
    source_map::SourceMapEntryView,
    statements::Pattern as MatchPatternView,
    text_rows::EchoView,
};
pub use control::{
    CallView, ConditionChildren, ConditionRef, ConditionView, MatchArmView, StatementKindView,
    StatementView,
};
pub use data::{EffectView, MappingView, MetadataValueView, MetadataView};
pub use sequence::{Arguments, InterpolationBindings, ReasonBindings, Rows, Scalars};
pub use text::{ChoiceView, InterpolationView, LineView};

/// A short, copyable borrow of an immutable compiled asset.
#[derive(Clone, Copy)]
pub struct DialogueRef<'a>(Storage<'a>);

#[derive(Clone, Copy)]
enum Storage<'a> {
    Owned(&'a CompiledDialogue),
    Flat(&'a FlatDialogue<'a>),
}

impl std::fmt::Debug for DialogueRef<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DialogueRef")
            .field("asset_id", &self.header().asset_id())
            .finish_non_exhaustive()
    }
}

impl<'a> From<&'a CompiledDialogue> for DialogueRef<'a> {
    fn from(value: &'a CompiledDialogue) -> Self {
        Self(Storage::Owned(value))
    }
}

impl<'a, 'bytes: 'a> From<&'a FlatDialogue<'bytes>> for DialogueRef<'a> {
    fn from(value: &'a FlatDialogue<'bytes>) -> Self {
        Self(Storage::Flat(value))
    }
}

impl<'a> DialogueRef<'a> {
    /// Read the logical header. Owned payloads may contain an unsupported version.
    #[inline]
    pub fn header(self) -> CompiledAssetHeaderView<'a> {
        self.0.rows().header()
    }

    pub fn default_block(self) -> BlockIndex {
        self.header().default_block()
    }

    /// The prepared identity of the ordered source list.
    pub fn source_digest(self) -> SourceDigest {
        match self.0 {
            Storage::Owned(asset) => asset.source_digest,
            Storage::Flat(asset) => asset.source_digest,
        }
    }

    /// Borrow the identity of a validated byte-backed dialogue without preparing an owned asset.
    #[inline]
    pub fn flat_content_fingerprint(self) -> Option<&'a ContentFingerprint> {
        match self.0 {
            Storage::Flat(asset) => Some(asset.content_fingerprint()),
            Storage::Owned(_) => None,
        }
    }

    /// Borrow the cached canonical identity, preparing it on first use for a cold owned asset.
    pub fn content_fingerprint(
        self,
    ) -> Result<&'a ContentFingerprint, &'a CompiledAssetEncodeError> {
        match self.0 {
            Storage::Owned(dialogue) => dialogue.content_fingerprint(),
            Storage::Flat(flat) => Ok(flat.content_fingerprint()),
        }
    }
}

impl<'a> Storage<'a> {
    #[inline(always)]
    fn rows(self) -> RowSource<'a> {
        match self {
            Self::Owned(asset) => RowSource::owned(asset),
            Self::Flat(asset) => RowSource::flat(&asset.scene),
        }
    }

    #[inline(always)]
    fn read<T>(
        self,
        owned: impl FnOnce(&'a CompiledDialogue) -> T,
        flat: impl FnOnce(&'a Scene<'a>) -> T,
    ) -> T {
        self.rows().read(owned, flat)
    }
}

/// Logical rows independent of the fingerprint of an asset under construction.
#[derive(Clone, Copy)]
pub(in crate::compiled) struct RowSource<'a>(RowStorage<'a>);

#[derive(Clone, Copy)]
enum RowStorage<'a> {
    Owned(&'a CompiledDialogue),
    Flat(&'a Scene<'a>),
}

impl<'a> RowSource<'a> {
    pub(in crate::compiled) fn owned(asset: &'a CompiledDialogue) -> Self {
        Self(RowStorage::Owned(asset))
    }

    pub(in crate::compiled::flat) fn flat(scene: &'a Scene<'a>) -> Self {
        Self(RowStorage::Flat(scene))
    }

    #[inline(always)]
    fn read<T>(
        self,
        owned: impl FnOnce(&'a CompiledDialogue) -> T,
        flat: impl FnOnce(&'a Scene<'a>) -> T,
    ) -> T {
        match self.0 {
            RowStorage::Owned(asset) => owned(asset),
            RowStorage::Flat(scene) => flat(scene),
        }
    }

    #[inline]
    pub(in crate::compiled) fn header(self) -> CompiledAssetHeaderView<'a> {
        let dialogue = match self.0 {
            RowStorage::Owned(dialogue) => dialogue,
            RowStorage::Flat(scene) => return scene.header,
        };
        let header = &dialogue.header;
        CompiledAssetHeaderView {
            format_version: header.format_version,
            compiler_compatibility_version: header.compiler_compatibility_version,
            primary_encoding: header.primary_encoding,
            inspection_encoding: header.inspection_encoding,
            compiler_version: header.compiler_version.as_str(),
            asset_id: header.asset_id.as_str(),
            source_map_id: header.source_map_id.as_str(),
            schema_fingerprint: (&header.schema_fingerprint).into(),
            default_block: dialogue.default_block,
        }
    }
}

/// An invalid index, range, or reference in a compiled asset.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum DialogueReadError {
    #[error("{table} index {index} is out of range")]
    Index { table: &'static str, index: usize },
    #[error("{table} range {start} + {len} exceeds table length {table_len}")]
    Range {
        table: &'static str,
        start: u32,
        len: u32,
        table_len: usize,
    },
    #[error("{table} lookup has {entries} entries for {rows} table rows")]
    LookupLength {
        table: &'static str,
        entries: usize,
        rows: usize,
    },
    #[error("{table} lookup points to a different ID at index {index}")]
    LookupMismatch { table: &'static str, index: u32 },
    #[error("invalid {0} row")]
    InvalidRow(&'static str),
}

type Read<T> = Result<T, DialogueReadError>;

fn at<T>(row: Option<T>, table: &'static str, index: usize) -> Read<T> {
    row.ok_or(DialogueReadError::Index { table, index })
}

fn ordinal(index: usize, table: &'static str) -> Read<u32> {
    u32::try_from(index).map_err(|_| DialogueReadError::Index { table, index })
}
