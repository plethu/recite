use super::{CompiledAssetEncodeError, CompiledDialogue, CompiledValueError};

pub const BLAKE3_DIGEST_LEN: usize = 32;

#[must_use]
pub fn canonical_source_fingerprint(source: &str) -> ContentFingerprint {
    canonical_blake3_fingerprint(source.as_bytes())
}

#[must_use]
pub(crate) fn canonical_blake3_fingerprint(bytes: &[u8]) -> ContentFingerprint {
    let digest = blake3::hash(bytes);
    ContentFingerprint {
        algorithm: FingerprintAlgorithm::blake3(),
        digest: FingerprintDigest(digest.as_bytes().to_vec()),
    }
}

/// Fixed-size identity of the ordered compiled source filenames and fingerprints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceDigest(blake3::Hash);

impl SourceDigest {
    pub(super) fn from_rows<'a, E>(
        rows: impl ExactSizeIterator<Item = Result<super::views::SourceFileView<'a>, E>>,
    ) -> Result<Self, E> {
        let mut hasher = blake3::Hasher::new_derive_key("Recite compiled source list");
        hasher.update(&(rows.len() as u64).to_le_bytes());
        for row in rows {
            let row = row?;
            for field in [row.path.as_bytes(), row.algorithm.as_bytes(), row.digest] {
                hasher.update(&(field.len() as u64).to_le_bytes());
                hasher.update(field);
            }
        }
        Ok(Self(hasher.finalize()))
    }
}

/// Return the canonical full-payload identity of a compiled dialogue.
///
/// The digest covers the exact bytes emitted by the v0 compiled-asset encoder,
/// including every header and semantic table. It is a content identity, not
/// an authenticity proof; untrusted persisted identities still require the
/// host's trust boundary.
pub fn canonical_compiled_dialogue_fingerprint(
    dialogue: &CompiledDialogue,
) -> Result<ContentFingerprint, CompiledAssetEncodeError> {
    dialogue
        .content_fingerprint()
        .cloned()
        .map_err(Clone::clone)
}

pub(super) fn compute_canonical_compiled_dialogue_fingerprint(
    dialogue: &CompiledDialogue,
) -> Result<ContentFingerprint, CompiledAssetEncodeError> {
    let capacity = fingerprint_buffer_capacity([
        dialogue.statements.len(),
        dialogue.lines.len(),
        dialogue.choices.len(),
        dialogue.source_maps.len(),
    ]);
    hash_canonical(capacity, |writer| {
        super::messagepack::write_compiled_dialogue_messagepack(dialogue, writer)
    })
}

pub(super) fn hash_canonical<E: From<CompiledAssetEncodeError>>(
    capacity: usize,
    write: impl FnOnce(&mut std::io::BufWriter<blake3::Hasher>) -> Result<(), E>,
) -> Result<ContentFingerprint, E> {
    let mut writer = std::io::BufWriter::with_capacity(capacity, blake3::Hasher::new());
    write(&mut writer)?;
    let hasher = writer
        .into_inner()
        .map_err(|error| CompiledAssetEncodeError::MessagePack(error.to_string()))?;
    Ok(ContentFingerprint {
        algorithm: FingerprintAlgorithm::blake3(),
        digest: FingerprintDigest(hasher.finalize().as_bytes().to_vec()),
    })
}

fn fingerprint_buffer_capacity(rows: [usize; 4]) -> usize {
    // Measured scratch heuristic: 64 bytes per row batches hashing for SIMD
    // while keeping single-passage previews at 1 KiB.
    let rows = rows
        .into_iter()
        .fold(0usize, usize::saturating_add)
        .saturating_mul(64);
    1usize << rows.clamp(1024, 64 * 1024).ilog2()
}

macro_rules! define_non_empty_string {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, CompiledValueError> {
                let value = value.into();
                if value.trim().is_empty() {
                    return Err(CompiledValueError::EmptyValue {
                        kind: stringify!($name),
                    });
                }

                Ok(Self(value))
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

define_non_empty_string!(FingerprintAlgorithm);

impl FingerprintAlgorithm {
    #[must_use]
    pub fn blake3() -> Self {
        Self("blake3".to_owned())
    }

    fn expected_digest_len(&self) -> Option<usize> {
        match self.as_str() {
            "blake3" => Some(BLAKE3_DIGEST_LEN),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct FingerprintDigest(Vec<u8>);

impl FingerprintDigest {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Result<Self, CompiledValueError> {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return Err(CompiledValueError::EmptyValue {
                kind: "FingerprintDigest",
            });
        }

        Ok(Self(bytes))
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct ContentFingerprint {
    algorithm: FingerprintAlgorithm,
    digest: FingerprintDigest,
}

impl ContentFingerprint {
    pub fn new(
        algorithm: FingerprintAlgorithm,
        digest: FingerprintDigest,
    ) -> Result<Self, CompiledValueError> {
        if let Some(expected) = algorithm.expected_digest_len() {
            let actual = digest.as_bytes().len();
            if actual != expected {
                return Err(CompiledValueError::InvalidFingerprintDigestLength {
                    algorithm: "blake3",
                    expected,
                    actual,
                });
            }
        }

        Ok(Self { algorithm, digest })
    }

    pub fn blake3(digest: impl Into<Vec<u8>>) -> Result<Self, CompiledValueError> {
        Self::new(
            FingerprintAlgorithm::blake3(),
            FingerprintDigest::new(digest)?,
        )
    }

    #[must_use]
    pub fn algorithm(&self) -> &FingerprintAlgorithm {
        &self.algorithm
    }

    #[must_use]
    pub fn digest(&self) -> &FingerprintDigest {
        &self.digest
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum SchemaFingerprint {
    Fingerprint(ContentFingerprint),
    NoSchema,
}
