use std::{fmt, sync::Arc};

use recite_core::compiled::{
    CompiledDialogue, ContentFingerprint, DialogueRef, FlatAssetError, FlatDialogue,
};

use crate::{AdapterError, AdapterErrorKind, AdapterResult};

self_cell::self_cell! {
    struct StoredFlat {
        owner: Vec<u8>,
        #[covariant]
        dependent: FlatDialogue,
    }
}

#[derive(Clone)]
enum Storage {
    Owned(Arc<CompiledDialogue>),
    Flat(Arc<StoredFlat>),
}

/// An immutable compiled asset that can be shared between adapter owners.
#[derive(Clone)]
pub struct LoadedDialogue(Storage);

impl fmt::Debug for LoadedDialogue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoadedDialogue")
            .field("asset_id", &self.asset_id())
            .finish_non_exhaustive()
    }
}

impl LoadedDialogue {
    /// Validates the canonical payload identity once before making the asset live.
    pub fn new(dialogue: CompiledDialogue) -> AdapterResult<Self> {
        Self::from_shared(Arc::new(dialogue))
    }

    /// Copies flat compiled bytes into a retained buffer and validates the asset.
    pub fn from_bytes(bytes: &[u8]) -> AdapterResult<Self> {
        u32::try_from(bytes.len()).map_err(|_| FlatAssetError::AssetTooLarge)?;
        let mut retained = Vec::new();
        retained.try_reserve_exact(bytes.len()).map_err(|error| {
            AdapterError::with_detail(AdapterErrorKind::AssetLoadOrDecode, error.to_string())
        })?;
        retained.extend_from_slice(bytes);
        Self::from_vec(retained)
    }

    /// Takes ownership of flat compiled bytes and validates the asset in place.
    pub fn from_vec(bytes: Vec<u8>) -> AdapterResult<Self> {
        let stored = StoredFlat::try_new(bytes, |bytes| FlatDialogue::read(bytes))?;
        Ok(Self(Storage::Flat(Arc::new(stored))))
    }

    /// Shares a compiled asset without exposing mutable payload access.
    pub fn from_shared(dialogue: Arc<CompiledDialogue>) -> AdapterResult<Self> {
        dialogue.content_fingerprint().map_err(|error| {
            AdapterError::with_detail(AdapterErrorKind::AssetLoadOrDecode, error.to_string())
        })?;
        Ok(Self(Storage::Owned(dialogue)))
    }

    #[must_use]
    pub fn dialogue(&self) -> DialogueRef<'_> {
        match &self.0 {
            Storage::Owned(asset) => asset.as_ref().into(),
            Storage::Flat(asset) => asset.borrow_dependent().into(),
        }
    }

    pub fn content_fingerprint(&self) -> AdapterResult<&ContentFingerprint> {
        self.dialogue().content_fingerprint().map_err(|error| {
            AdapterError::with_detail(AdapterErrorKind::AssetLoadOrDecode, error.to_string())
        })
    }

    /// A readable rendering of the validated canonical compiled-payload identity.
    pub fn content_identity(&self) -> AdapterResult<String> {
        let fingerprint = self.content_fingerprint()?;
        Ok(format!(
            "{}:{}",
            fingerprint.algorithm().as_str(),
            hex::encode(fingerprint.digest().as_bytes())
        ))
    }

    #[must_use]
    pub fn asset_id(&self) -> &str {
        self.dialogue().header().asset_id()
    }
}
