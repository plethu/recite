use recite_adapter::{LoadedDialogue, host_output::HostCalls};
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use recite_core::compiled::{decode_compiled_dialogue_messagepack, views::SchemaFingerprintView};

use crate::buffer::checked_bytes;
use crate::error::set_last_error;
use crate::handle::AssetHandle;

type AssetMap = Mutex<BTreeMap<AssetHandle, LoadedDialogue>>;

pub(crate) fn assets() -> &'static AssetMap {
    static ASSETS: OnceLock<AssetMap> = OnceLock::new();
    ASSETS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Locks the asset registry, recovering it after a contained panic.
///
/// Holders only insert or remove whole immutable assets, so a panic while the lock was held
/// cannot leave the map half-updated.
pub(crate) fn lock_assets() -> std::sync::MutexGuard<'static, BTreeMap<AssetHandle, LoadedDialogue>>
{
    assets().lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn find_asset(handle: AssetHandle) -> Option<LoadedDialogue> {
    lock_assets().get(&handle).cloned()
}

/// Loads and decodes a compiled Recite asset from a byte slice.
///
/// On success writes a non-zero handle to `*asset_handle_out` and returns
/// `RECITE_OK`. On failure returns a negative status code and sets the
/// thread-local error message.
///
/// The asset handle is valid until `recite_asset_free` is called.
///
/// # Safety
/// `bytes` must be non-null. When `len` does not exceed the maximum value
/// representable by Rust `isize`, it must be valid for `len` bytes. Larger
/// lengths are rejected with `RECITE_STATUS_VALIDATION` before `bytes` is
/// read. `asset_handle_out` must be a valid non-null pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_asset_load(
    bytes: *const u8,
    len: usize,
    asset_handle_out: *mut u64,
) -> crate::ReciteStatus {
    crate::boundary::contain_panics(|| {
        if bytes.is_null() || asset_handle_out.is_null() {
            set_last_error("null pointer argument");
            return crate::ReciteStatus::Validation;
        }
        let bytes_slice = match unsafe { checked_bytes(bytes, len, "asset bytes") } {
            Ok(bytes_slice) => bytes_slice,
            Err(error) => {
                set_last_error(&error);
                return crate::ReciteStatus::Validation;
            }
        };
        let loaded = decode_compiled_dialogue_messagepack(bytes_slice)
            .map_err(|error| error.to_string())
            .and_then(|dialogue| {
                LoadedDialogue::new(dialogue).map_err(|error| error.message().to_owned())
            });
        match loaded {
            Ok(dialogue) => {
                let handle = AssetHandle::allocate();
                lock_assets().insert(handle, dialogue);
                unsafe { *asset_handle_out = handle.to_abi() };
                crate::ReciteStatus::Ok
            }
            Err(e) => {
                set_last_error(&e);
                crate::ReciteStatus::AssetLoadOrDecode
            }
        }
    })
}

/// Frees an asset handle.
///
/// If sessions that reference this asset are still alive, their internal
/// `Arc` reference keeps the underlying data alive until those sessions are
/// also freed.
#[unsafe(no_mangle)]
pub extern "C" fn recite_asset_free(asset_handle: u64) {
    crate::boundary::contain_panics(|| {
        let asset_handle = AssetHandle::from_abi(asset_handle);
        let removed = lock_assets().remove(&asset_handle);
        drop(removed);
    })
}

#[derive(serde::Serialize)]
struct FingerprintInfo<'a> {
    algorithm: &'a str,
    digest: &'a serde_bytes::Bytes,
}

impl<'a> From<&'a recite_core::compiled::ContentFingerprint> for FingerprintInfo<'a> {
    fn from(value: &'a recite_core::compiled::ContentFingerprint) -> Self {
        Self {
            algorithm: value.algorithm().as_str(),
            digest: serde_bytes::Bytes::new(value.digest().as_bytes()),
        }
    }
}

#[derive(serde::Serialize)]
struct AssetInfo<'a> {
    asset_info_format_version: u16,
    asset_id: &'a str,
    content_fingerprint: FingerprintInfo<'a>,
    schema_fingerprint: Option<FingerprintInfo<'a>>,
    format_version: u16,
    compiler_compatibility_version: u16,
    compiler_version: &'a str,
    source_map_id: &'a str,
}

/// Returns versioned metadata for an already validated compiled asset.
///
/// The fingerprint fields report the existing canonical payload identity;
/// runtime session compatibility remains authoritative. On success, `info_out`
/// owns a MessagePack named-map buffer and must be freed with `recite_buffer_free`.
///
/// # Safety
/// `info_out` must be a valid non-null pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_asset_info(
    asset_handle: u64,
    info_out: *mut crate::buffer::ReciteBuffer,
) -> crate::ReciteStatus {
    crate::boundary::contain_panics(|| {
        let asset_handle = AssetHandle::from_abi(asset_handle);
        if info_out.is_null() {
            set_last_error("null pointer argument");
            return crate::ReciteStatus::Validation;
        }
        let Some(dialogue) = find_asset(asset_handle) else {
            set_last_error("unknown asset handle");
            return crate::ReciteStatus::InvalidHandle;
        };
        let fingerprint = match dialogue.content_fingerprint() {
            Ok(value) => value,
            Err(error) => {
                set_last_error(&error.to_string());
                return crate::ReciteStatus::AssetLoadOrDecode;
            }
        };
        let header = dialogue.dialogue().header();
        let schema_fingerprint = match header.schema_fingerprint() {
            SchemaFingerprintView::Fingerprint { algorithm, digest } => Some(FingerprintInfo {
                algorithm,
                digest: serde_bytes::Bytes::new(digest),
            }),
            SchemaFingerprintView::NoSchema => None,
        };
        let info = AssetInfo {
            asset_info_format_version: 0,
            asset_id: header.asset_id(),
            content_fingerprint: fingerprint.into(),
            schema_fingerprint,
            format_version: header.format_version(),
            compiler_compatibility_version: header.compiler_compatibility_version(),
            compiler_version: header.compiler_version(),
            source_map_id: header.source_map_id(),
        };
        match rmp_serde::to_vec_named(&info) {
            Ok(bytes) => {
                unsafe { *info_out = crate::buffer::ReciteBuffer::from_bytes(bytes) };
                crate::ReciteStatus::Ok
            }
            Err(error) => {
                set_last_error(&format!("failed to encode asset info: {error}"));
                crate::ReciteStatus::DialogueFault
            }
        }
    })
}

/// Lists the effects and conditions a compiled asset uses, so a host can check it handles them.
///
/// On success, `calls_out` owns a MessagePack map of `effects` and `conditions`, each an array of
/// `function` and `args` maps, and must be freed with `recite_buffer_free`. Arguments are encoded
/// as a condition callback receives them.
///
/// # Safety
/// `calls_out` must be a valid non-null pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_asset_calls(
    asset_handle: u64,
    calls_out: *mut crate::buffer::ReciteBuffer,
) -> crate::ReciteStatus {
    crate::boundary::contain_panics(|| {
        if calls_out.is_null() {
            set_last_error("null pointer argument");
            return crate::ReciteStatus::Validation;
        }
        let asset_handle = AssetHandle::from_abi(asset_handle);
        let Some(dialogue) = find_asset(asset_handle) else {
            set_last_error("unknown asset handle");
            return crate::ReciteStatus::InvalidHandle;
        };
        let calls = match HostCalls::new(dialogue.dialogue()) {
            Ok(calls) => calls,
            Err(error) => {
                set_last_error(error.message());
                return crate::ReciteStatus::AssetLoadOrDecode;
            }
        };
        match rmp_serde::to_vec_named(&calls) {
            Ok(bytes) => {
                unsafe { *calls_out = crate::buffer::ReciteBuffer::from_bytes(bytes) };
                crate::ReciteStatus::Ok
            }
            Err(error) => {
                set_last_error(&format!("failed to encode asset calls: {error}"));
                crate::ReciteStatus::DialogueFault
            }
        }
    })
}
