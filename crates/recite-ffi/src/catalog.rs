use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use recite_adapter::{AdapterError, ReciteDialogueCatalog};
use recite_core::LocaleId;

use crate::buffer::checked_bytes;
use crate::error::{ReciteStatus, set_last_error};
use crate::handle::{CatalogHandle, SessionHandle};
use crate::session::{FfiLocaleSource, ensure_session_thread, lock_sessions};

type CatalogMap = Mutex<BTreeMap<CatalogHandle, Arc<ReciteDialogueCatalog>>>;

fn catalogs() -> &'static CatalogMap {
    static CATALOGS: OnceLock<CatalogMap> = OnceLock::new();
    CATALOGS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Locks the catalogue registry, recovering it after a contained panic.
///
/// Holders only insert, remove or replace whole immutable catalogues, so a panic while the lock
/// was held cannot leave the map or a catalogue half-updated.
pub(crate) fn lock_catalogs()
-> std::sync::MutexGuard<'static, BTreeMap<CatalogHandle, Arc<ReciteDialogueCatalog>>> {
    catalogs().lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn catalog_for_handle(
    handle: CatalogHandle,
) -> Result<Arc<ReciteDialogueCatalog>, ReciteStatus> {
    lock_catalogs().get(&handle).cloned().ok_or_else(|| {
        set_last_error("unknown catalogue handle");
        ReciteStatus::InvalidHandle
    })
}

/// Creates an empty owned dialogue catalogue handle.
///
/// # Safety
/// `catalog_handle_out` must be a valid non-null pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_catalog_create(catalog_handle_out: *mut u64) -> ReciteStatus {
    crate::boundary::contain_panics(|| {
        if catalog_handle_out.is_null() {
            set_last_error("null pointer argument");
            return ReciteStatus::Validation;
        }
        let handle = CatalogHandle::allocate();
        lock_catalogs().insert(handle, Arc::new(ReciteDialogueCatalog::new()));
        unsafe { *catalog_handle_out = handle.to_abi() };
        ReciteStatus::Ok
    })
}

/// Atomically merges one writer-owned gettext PO document into a catalogue.
/// Existing sessions retain their attached catalogue revision.
///
/// # Safety
/// `locale` must point to a valid NUL-terminated UTF-8 string. `po_bytes`
/// must be valid for `po_len` bytes when non-null and within `isize::MAX`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_catalog_add_po(
    catalog_handle: u64,
    locale: *const c_char,
    po_bytes: *const u8,
    po_len: usize,
) -> ReciteStatus {
    crate::boundary::contain_panics(|| {
        let catalog_handle = CatalogHandle::from_abi(catalog_handle);
        if locale.is_null() || po_bytes.is_null() {
            set_last_error("null pointer argument");
            return ReciteStatus::Validation;
        }
        let locale = match unsafe { CStr::from_ptr(locale) }.to_str() {
            Ok(locale) => locale,
            Err(_) => {
                set_last_error("locale is not valid UTF-8");
                return ReciteStatus::Validation;
            }
        };
        let bytes = match unsafe { checked_bytes(po_bytes, po_len, "PO bytes") } {
            Ok(bytes) => bytes,
            Err(error) => {
                set_last_error(&error);
                return ReciteStatus::Validation;
            }
        };
        let source = match std::str::from_utf8(bytes) {
            Ok(source) => source,
            Err(_) => {
                set_last_error("PO bytes are not valid UTF-8");
                return ReciteStatus::Localisation;
            }
        };
        let locale = match LocaleId::new(locale).map_err(AdapterError::from) {
            Ok(locale) => locale,
            Err(error) => {
                set_last_error(&error.to_string());
                return ReciteStatus::from(error);
            }
        };
        // Merge into a copy outside the lock, so a panicking import leaves the registry intact.
        // Each merge copies the catalogue once; PO files are added at load time, not per line.
        loop {
            let current = match catalog_for_handle(catalog_handle) {
                Ok(current) => current,
                Err(status) => return status,
            };
            let mut merged = ReciteDialogueCatalog::clone(&current);
            if let Err(error) = merged.import_po(&locale, "<ffi catalog>", source) {
                set_last_error(&error.to_string());
                return ReciteStatus::from(error);
            }
            let mut guard = lock_catalogs();
            let Some(slot) = guard.get_mut(&catalog_handle) else {
                set_last_error("unknown catalogue handle");
                return ReciteStatus::InvalidHandle;
            };
            // Another merge into this handle landed first: merge again onto its result.
            if Arc::ptr_eq(slot, &current) {
                *slot = Arc::new(merged);
                return ReciteStatus::Ok;
            }
        }
    })
}

/// Releases a catalogue handle. Sessions retain their attached revision.
#[unsafe(no_mangle)]
pub extern "C" fn recite_catalog_free(catalog_handle: u64) {
    crate::boundary::contain_panics(|| {
        let catalog_handle = CatalogHandle::from_abi(catalog_handle);
        lock_catalogs().remove(&catalog_handle);
    })
}

/// Attaches one owned catalogue revision to a session, replacing its locale
/// callback. An absent session locale still uses authored source text.
#[unsafe(no_mangle)]
pub extern "C" fn recite_session_set_catalog(
    session_handle: u64,
    catalog_handle: u64,
) -> ReciteStatus {
    crate::boundary::contain_panics(|| {
        let session_handle = SessionHandle::from_abi(session_handle);
        let catalog_handle = CatalogHandle::from_abi(catalog_handle);
        let mut guard = match lock_sessions() {
            Ok(guard) => guard,
            Err(status) => return status,
        };
        let Some(session) = guard.get_mut(&session_handle) else {
            set_last_error("unknown session handle");
            return ReciteStatus::InvalidHandle;
        };
        if let Err(status) = ensure_session_thread(session) {
            return status;
        }
        let catalog = match catalog_for_handle(catalog_handle) {
            Ok(catalog) => catalog,
            Err(status) => return status,
        };
        session.locale_source = FfiLocaleSource::Catalog(catalog);
        ReciteStatus::Ok
    })
}
