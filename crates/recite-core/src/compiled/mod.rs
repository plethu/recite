/// Maximum number of child edges from a compiled condition root to a leaf.
pub const MAX_COMPILED_CONDITION_DEPTH: usize = 128;

mod calls;
mod dialogue;
mod fingerprint;
mod flat;
mod header;
mod lookup;
mod messagepack;
mod rows;
mod source_paths;
mod table;
mod wire;

pub use dialogue::CompiledDialogue;
pub(crate) use fingerprint::canonical_blake3_fingerprint;
pub use fingerprint::{
    BLAKE3_DIGEST_LEN, ContentFingerprint, FingerprintAlgorithm, FingerprintDigest,
    SchemaFingerprint, SourceDigest, canonical_compiled_dialogue_fingerprint,
    canonical_source_fingerprint,
};
pub use flat::{
    CompiledAssetHeaderView, FlatAssetError, FlatDialogue, encode_compiled_dialogue, views,
};
pub use header::{
    COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0, CompiledAssetEncoding,
    CompiledAssetHeader, CompiledAssetId, CompiledInspectionEncoding, CompilerVersion, SourceMapId,
};
pub use lookup::{
    BlockLookupEntry, BlockLookupTable, ChoiceLookupEntry, ChoiceLookupTable, LineLookupEntry,
    LineLookupTable,
};
pub use messagepack::{
    CompiledAssetDecodeError, CompiledAssetEncodeError, decode_compiled_dialogue_messagepack,
    encode_compiled_dialogue_messagepack, encode_compiled_dialogue_messagepack_under,
    messagepack_array_len, messagepack_u16, split_compiled_dialogue_messagepack,
    validate_compiled_dialogue,
};
pub use rows::{
    CompiledArgument, CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
    CompiledAvailabilityReasonArgValue, CompiledBlock, CompiledChoice, CompiledChoiceEcho,
    CompiledConditionAvailabilityReason, CompiledConditionCall, CompiledConditionExpression,
    CompiledDialoguePayload, CompiledDivertTarget, CompiledEffect, CompiledInterpolationBinding,
    CompiledInterpolationMode, CompiledLine, CompiledMatchArm, CompiledMatchPattern,
    CompiledMetadataEntry, CompiledSourceFile, CompiledSourceMapEntry, CompiledSpeaker,
    CompiledStatement, CompiledStatementKind,
};
pub use source_paths::project_source_candidates;
pub use table::{
    BlockIndex, BranchArm, ChoiceIndex, ChoiceRange, EffectIndex, LineIndex, MatchArmIndex,
    MatchArmRange, MetadataIndex, MetadataRange, SourceFileIndex, SourceMapIndex, SpeakerIndex,
    StatementIndex, StatementRange, TableRange,
};
pub use views::DialogueRef;
pub use wire::*;

/// Error returned when constructing constrained compiled model values.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CompiledValueError {
    EmptyValue {
        kind: &'static str,
    },
    InvalidFingerprintDigestLength {
        algorithm: &'static str,
        expected: usize,
        actual: usize,
    },
    UnsortedLookupTable {
        table: &'static str,
        previous: String,
        current: String,
    },
}

impl std::fmt::Display for CompiledValueError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyValue { kind } => write!(formatter, "{kind} must not be empty"),
            Self::InvalidFingerprintDigestLength {
                algorithm,
                expected,
                actual,
            } => write!(
                formatter,
                "{algorithm} fingerprint digest must be {expected} bytes, got {actual}"
            ),
            Self::UnsortedLookupTable {
                table,
                previous,
                current,
            } => write!(
                formatter,
                "{table} lookup entries must be strictly sorted and unique, got `{previous}` before `{current}`"
            ),
        }
    }
}

impl std::error::Error for CompiledValueError {}
