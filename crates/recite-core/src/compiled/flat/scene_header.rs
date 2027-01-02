use super::{Envelope, index, wire_size};
use crate::compiled::{
    BLAKE3_DIGEST_LEN, BlockIndex, COMPILED_ASSET_FORMAT_VERSION_V0,
    COMPILER_COMPATIBILITY_VERSION_V0, CompiledAssetEncoding, CompiledAssetHeader,
    CompiledInspectionEncoding, SchemaFingerprint,
};
use crate::compiled::{
    CompiledAssetId, CompiledValueError, CompilerVersion, ContentFingerprint, FingerprintAlgorithm,
    FingerprintDigest, SourceMapId,
};

#[cfg(test)]
mod tests;

const HEADER_TABLE: usize = 0;
const SCHEMA_DIGEST_TABLE: usize = 1;
pub(super) const SCENE_HEADER_WIDTHS: [u32; 2] = [32, 1];
const RECORD_LEN: usize = SCENE_HEADER_WIDTHS[HEADER_TABLE] as usize;
const HAS_SCHEMA_FINGERPRINT: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SceneHeaderError {
    Table,
    Versions { format: u32, compatibility: u32 },
    Flags,
    Strings,
    Fingerprint,
    Size,
    Allocation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SchemaFingerprintView<'a> {
    NoSchema,
    Fingerprint {
        algorithm: &'a str,
        digest: &'a [u8],
    },
}

impl<'a> From<&'a SchemaFingerprint> for SchemaFingerprintView<'a> {
    fn from(fingerprint: &'a SchemaFingerprint) -> Self {
        match fingerprint {
            SchemaFingerprint::NoSchema => Self::NoSchema,
            SchemaFingerprint::Fingerprint(value) => Self::Fingerprint {
                algorithm: value.algorithm().as_str(),
                digest: value.digest().as_bytes(),
            },
        }
    }
}

/// Borrowed compiler metadata from a compiled asset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompiledAssetHeaderView<'a> {
    pub(super) format_version: u16,
    pub(super) compiler_compatibility_version: u16,
    pub(super) primary_encoding: CompiledAssetEncoding,
    pub(super) inspection_encoding: CompiledInspectionEncoding,
    pub(super) compiler_version: &'a str,
    pub(super) asset_id: &'a str,
    pub(super) source_map_id: &'a str,
    pub(super) schema_fingerprint: SchemaFingerprintView<'a>,
    // The block-table reader owns the bounds check for this index.
    pub(super) default_block: BlockIndex,
}

impl<'a> CompiledAssetHeaderView<'a> {
    /// Stable asset identifier used when restoring saved dialogue.
    pub fn asset_id(&self) -> &'a str {
        self.asset_id
    }

    /// Stable source-map identifier.
    pub fn source_map_id(&self) -> &'a str {
        self.source_map_id
    }

    /// Version of the compiler that produced the asset's logical content.
    pub fn compiler_version(&self) -> &'a str {
        self.compiler_version
    }

    /// The default block index recorded in the asset.
    pub fn default_block(&self) -> BlockIndex {
        self.default_block
    }

    pub fn format_version(&self) -> u16 {
        self.format_version
    }

    pub fn compiler_compatibility_version(&self) -> u16 {
        self.compiler_compatibility_version
    }

    pub fn primary_encoding(&self) -> CompiledAssetEncoding {
        self.primary_encoding
    }

    pub fn inspection_encoding(&self) -> CompiledInspectionEncoding {
        self.inspection_encoding
    }

    pub fn schema_fingerprint(&self) -> SchemaFingerprintView<'a> {
        self.schema_fingerprint
    }

    /// Copy the logical metadata without materializing any dialogue rows.
    pub fn to_owned_header(&self) -> Result<CompiledAssetHeader, CompiledValueError> {
        let schema_fingerprint = match self.schema_fingerprint {
            SchemaFingerprintView::NoSchema => SchemaFingerprint::NoSchema,
            SchemaFingerprintView::Fingerprint { algorithm, digest } => {
                SchemaFingerprint::Fingerprint(ContentFingerprint::new(
                    FingerprintAlgorithm::new(algorithm)?,
                    FingerprintDigest::new(digest)?,
                )?)
            }
        };
        Ok(CompiledAssetHeader {
            format_version: self.format_version,
            compiler_compatibility_version: self.compiler_compatibility_version,
            primary_encoding: self.primary_encoding,
            inspection_encoding: self.inspection_encoding,
            compiler_version: CompilerVersion::new(self.compiler_version)?,
            asset_id: CompiledAssetId::new(self.asset_id)?,
            source_map_id: SourceMapId::new(self.source_map_id)?,
            schema_fingerprint,
        })
    }

    pub(super) fn read(envelope: &Envelope<'a>) -> Result<Self, SceneHeaderError> {
        let header = envelope
            .table(HEADER_TABLE)
            .ok_or(SceneHeaderError::Table)?;
        let digest = envelope
            .table(SCHEMA_DIGEST_TABLE)
            .ok_or(SceneHeaderError::Table)?;
        if header.row_count != 1
            || header.row_width != SCENE_HEADER_WIDTHS[HEADER_TABLE]
            || digest.row_width != SCENE_HEADER_WIDTHS[SCHEMA_DIGEST_TABLE]
        {
            return Err(SceneHeaderError::Table);
        }

        let [
            format,
            compatibility,
            flags,
            default_block,
            compiler_len,
            asset_len,
            source_map_len,
            algorithm_len,
        ] = header.rows.as_chunks::<4>().0
        else {
            return Err(SceneHeaderError::Table);
        };
        check_versions(
            u32::from_le_bytes(*format),
            u32::from_le_bytes(*compatibility),
        )?;
        let flags = u32::from_le_bytes(*flags);
        if flags & !HAS_SCHEMA_FINGERPRINT != 0 {
            return Err(SceneHeaderError::Flags);
        }

        let mut suffix = envelope.header_strings;
        let mut read_string = |len| take_string(&mut suffix, u32::from_le_bytes(len));
        let compiler_version = read_string(*compiler_len)?;
        let asset_id = read_string(*asset_len)?;
        let source_map_id = read_string(*source_map_len)?;
        let algorithm = read_string(*algorithm_len)?;
        if !suffix.is_empty()
            || [compiler_version, asset_id, source_map_id]
                .iter()
                .any(|value| value.trim().is_empty())
        {
            return Err(SceneHeaderError::Strings);
        }

        let schema_fingerprint = if flags == HAS_SCHEMA_FINGERPRINT {
            if algorithm.trim().is_empty()
                || digest.rows.is_empty()
                || (algorithm == "blake3" && digest.rows.len() != BLAKE3_DIGEST_LEN)
            {
                return Err(SceneHeaderError::Fingerprint);
            }
            SchemaFingerprintView::Fingerprint {
                algorithm,
                digest: digest.rows,
            }
        } else {
            if !algorithm.is_empty() || !digest.rows.is_empty() {
                return Err(SceneHeaderError::Fingerprint);
            }
            SchemaFingerprintView::NoSchema
        };

        // These are logical v0 identities, independent of the byte layout.
        Ok(Self {
            format_version: COMPILED_ASSET_FORMAT_VERSION_V0,
            compiler_compatibility_version: COMPILER_COMPATIBILITY_VERSION_V0,
            primary_encoding: CompiledAssetEncoding::MessagePack,
            inspection_encoding: CompiledInspectionEncoding::CompactJson,
            compiler_version,
            asset_id,
            source_map_id,
            schema_fingerprint,
            default_block: BlockIndex::new(u32::from_le_bytes(*default_block)),
        })
    }
}

pub(super) struct EncodedSceneHeader<'a> {
    header_bytes: [u8; RECORD_LEN],
    digest: &'a [u8],
    pub(super) header_strings: String,
}

impl<'a> EncodedSceneHeader<'a> {
    pub(super) fn encode(
        header: &'a CompiledAssetHeader,
        default_block: BlockIndex,
    ) -> Result<Self, SceneHeaderError> {
        let format = u32::from(header.format_version);
        let compatibility = u32::from(header.compiler_compatibility_version);
        check_versions(format, compatibility)?;
        let (flags, algorithm, digest) = match &header.schema_fingerprint {
            SchemaFingerprint::NoSchema => (0, "", &[][..]),
            SchemaFingerprint::Fingerprint(fingerprint) => (
                HAS_SCHEMA_FINGERPRINT,
                fingerprint.algorithm().as_str(),
                fingerprint.digest().as_bytes(),
            ),
        };

        let strings = [
            header.compiler_version.as_str(),
            header.asset_id.as_str(),
            header.source_map_id.as_str(),
            algorithm,
        ];
        let mut header_bytes = [0; RECORD_LEN];
        let (words, _) = header_bytes.as_chunks_mut::<4>();
        let (fixed, lengths) = words.split_at_mut(4);
        for (word, value) in
            fixed
                .iter_mut()
                .zip([format, compatibility, flags, default_block.as_u32()])
        {
            *word = value.to_le_bytes();
        }
        let mut suffix_len = 0u32;
        for (word, value) in lengths.iter_mut().zip(strings) {
            let len = wire_size(value.len()).map_err(|_| SceneHeaderError::Size)?;
            suffix_len = suffix_len.checked_add(len).ok_or(SceneHeaderError::Size)?;
            *word = len.to_le_bytes();
        }
        let mut header_strings = String::new();
        header_strings
            .try_reserve_exact(index(suffix_len).map_err(|_| SceneHeaderError::Size)?)
            .map_err(|_| SceneHeaderError::Allocation)?;
        for value in strings {
            header_strings.push_str(value);
        }
        Ok(Self {
            header_bytes,
            digest,
            header_strings,
        })
    }

    pub(super) fn tables(&self) -> [&[u8]; 2] {
        [&self.header_bytes, self.digest]
    }
}

fn check_versions(format: u32, compatibility: u32) -> Result<(), SceneHeaderError> {
    if format != u32::from(COMPILED_ASSET_FORMAT_VERSION_V0)
        || compatibility != u32::from(COMPILER_COMPATIBILITY_VERSION_V0)
    {
        return Err(SceneHeaderError::Versions {
            format,
            compatibility,
        });
    }
    Ok(())
}

fn take_string<'a>(suffix: &mut &'a str, len: u32) -> Result<&'a str, SceneHeaderError> {
    let len = usize::try_from(len).map_err(|_| SceneHeaderError::Strings)?;
    let (value, remaining) = suffix
        .split_at_checked(len)
        .ok_or(SceneHeaderError::Strings)?;
    *suffix = remaining;
    Ok(value)
}
