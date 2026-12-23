//! Resume saves across compiled revisions through the C ABI.

use recite_adapter::resume_names::fallback_reason_name;
use recite_adapter::{LoadedDialogue, PreparedRestore, SessionDriver};
use recite_runtime::resume::{ResumeLevel, ResumeOptions};

use crate::asset::lock_assets;
use crate::buffer::{ReciteBuffer, checked_bytes};
use crate::error::{ReciteStatus, set_last_error};
use crate::handle::{AssetHandle, SessionHandle};
use recite_adapter::host_output::HostRestoreReport;

/// Accept only a restore against the exact saved asset.
pub const RECITE_RESUME_LEVEL_EXACT: u32 = 0;
/// Also accept an asset whose saved block is unchanged.
pub const RECITE_RESUME_LEVEL_UNCHANGED_BLOCK: u32 = 1;
/// Also accept text-only edits in the saved block.
pub const RECITE_RESUME_LEVEL_TEXT_EDITED: u32 = 2;
/// Accept any deterministic relocation of the saved position.
pub const RECITE_RESUME_LEVEL_RELOCATED: u32 = 3;

/// Prepares a save against an asset that may be a patched revision of the
/// one it was saved against, without running traversal.
///
/// `max_level` is one of the `RECITE_RESUME_LEVEL_*` constants. On success,
/// `*report_out` receives a MessagePack named-map report (free it with
/// `recite_buffer_free`). Its `outcome` is `resumed`, with a prepared session
/// written to `*session_handle_out`, or `fallback`, with `*session_handle_out`
/// set to 0 and the saved block, deferred effects and pending blocking effect
/// in the report. Configure the prepared session, then call
/// `recite_session_begin`: it re-presents a pending prompt or re-emits a
/// pending blocking effect with its original request ID.
///
/// Malformed or unsupported snapshots, and snapshots of a different asset,
/// return an error status and allocate neither a handle nor a report.
///
/// # Safety
/// Both output pointers must be valid and non-null. `snapshot_bytes` must be
/// non-null and valid for `snapshot_len` bytes when the length fits Rust
/// `isize`; larger lengths are rejected before reading the snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_session_prepare_resume(
    asset_handle: u64,
    snapshot_bytes: *const u8,
    snapshot_len: usize,
    max_level: u32,
    session_handle_out: *mut u64,
    report_out: *mut ReciteBuffer,
) -> ReciteStatus {
    crate::boundary::contain_panics(|| {
        let asset_handle = AssetHandle::from_abi(asset_handle);
        if session_handle_out.is_null() || report_out.is_null() {
            set_last_error("null pointer argument");
            return ReciteStatus::Validation;
        }
        let Some(level) = level_from_abi(max_level) else {
            set_last_error(&format!("unknown resume level {max_level}"));
            return ReciteStatus::Validation;
        };
        let options = ResumeOptions::new().with_max_level(level);
        let (handle, prepared) =
            match unsafe { prepare(asset_handle, snapshot_bytes, snapshot_len, &options) } {
                Ok(prepared) => prepared,
                Err(status) => return status,
            };
        let report = match &prepared {
            PreparedRestore::Resumed(report) => HostRestoreReport::resumed(report),
            PreparedRestore::Fallback(fallback) => HostRestoreReport::fallback(fallback),
            _ => {
                set_last_error("unsupported resume outcome");
                return ReciteStatus::SaveLoadIncompatibility;
            }
        };
        match rmp_serde::to_vec_named(&report) {
            Ok(bytes) => {
                unsafe {
                    *session_handle_out = handle.map_or(0, SessionHandle::to_abi);
                    *report_out = ReciteBuffer::from_bytes(bytes);
                }
                ReciteStatus::Ok
            }
            Err(error) => {
                if let Some(handle) = handle
                    && let Ok(mut guard) = super::lock_sessions()
                {
                    guard.remove(&handle);
                }
                set_last_error(&format!("failed to encode resume report: {error}"));
                ReciteStatus::DialogueFault
            }
        }
    })
}

/// Resumes a save and begins it in one call, for hosts that need no
/// condition handlers, interpolation values or locale configuration.
///
/// Behaves like `recite_session_prepare_resume` followed by
/// `recite_session_begin`. A fallback writes the report, sets
/// `*session_handle_out` to 0 and leaves `*batch_out` empty.
///
/// # Safety
/// All output pointers must be valid and non-null. Snapshot bytes follow the
/// rules of `recite_session_prepare_resume`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_session_resume(
    asset_handle: u64,
    snapshot_bytes: *const u8,
    snapshot_len: usize,
    max_level: u32,
    session_handle_out: *mut u64,
    report_out: *mut ReciteBuffer,
    batch_out: *mut ReciteBuffer,
) -> ReciteStatus {
    crate::boundary::contain_panics(|| {
        if session_handle_out.is_null() || report_out.is_null() || batch_out.is_null() {
            set_last_error("null pointer argument");
            return ReciteStatus::Validation;
        }
        let mut handle = 0;
        let mut report = ReciteBuffer::null();
        let status = unsafe {
            recite_session_prepare_resume(
                asset_handle,
                snapshot_bytes,
                snapshot_len,
                max_level,
                &raw mut handle,
                &raw mut report,
            )
        };
        if status != ReciteStatus::Ok {
            return status;
        }
        if handle == 0 {
            unsafe {
                *session_handle_out = 0;
                *report_out = report;
                *batch_out = ReciteBuffer::null();
            }
            return ReciteStatus::Ok;
        }
        let status = unsafe {
            super::begin_and_publish(
                SessionHandle::from_abi(handle),
                session_handle_out,
                batch_out,
            )
        };
        if status == ReciteStatus::Ok {
            unsafe { *report_out = report };
        } else {
            unsafe { crate::buffer::recite_buffer_free(&raw mut report) };
        }
        status
    })
}

/// Prepares a restore; a resumed session is registered and its handle returned.
unsafe fn prepare(
    asset_handle: AssetHandle,
    snapshot_bytes: *const u8,
    snapshot_len: usize,
    options: &ResumeOptions,
) -> Result<(Option<SessionHandle>, PreparedRestore), ReciteStatus> {
    let bytes = match unsafe { checked_bytes(snapshot_bytes, snapshot_len, "snapshot bytes") } {
        Ok(bytes) => bytes,
        Err(error) => {
            set_last_error(&error);
            return Err(ReciteStatus::Validation);
        }
    };
    let Some(dialogue) = lock_assets().get(&asset_handle).cloned() else {
        set_last_error("unknown asset handle");
        return Err(ReciteStatus::InvalidHandle);
    };
    let mut driver = SessionDriver::new();
    let prepared = LoadedDialogue::from_shared(dialogue)
        .and_then(|asset| driver.prepare_restore(&asset, bytes, options))
        .map_err(|error| {
            set_last_error(&error.to_string());
            ReciteStatus::from(error)
        })?;
    if !matches!(prepared, PreparedRestore::Resumed(_)) {
        return Ok((None, prepared));
    }
    let handle = SessionHandle::allocate();
    let mut guard = super::lock_sessions()?;
    guard.insert(handle, super::FfiSession::prepared(driver));
    Ok((Some(handle), prepared))
}

/// Restores through the legacy exact-only entrypoints: any change to the
/// compiled asset is a save/load incompatibility.
pub(super) unsafe fn prepare_exact(
    asset_handle: AssetHandle,
    snapshot_bytes: *const u8,
    snapshot_len: usize,
) -> Result<SessionHandle, ReciteStatus> {
    match unsafe {
        prepare(
            asset_handle,
            snapshot_bytes,
            snapshot_len,
            &ResumeOptions::exact_only(),
        )
    }? {
        (Some(handle), _) => Ok(handle),
        (None, PreparedRestore::Fallback(fallback)) => {
            set_last_error(&format!(
                "save of block `{}` does not match this compiled asset ({}); use recite_session_prepare_resume to resume it in a patched asset",
                fallback.block_id,
                fallback_reason_name(&fallback.reason)
            ));
            Err(ReciteStatus::SaveLoadIncompatibility)
        }
        (None, _) => {
            set_last_error("unsupported resume outcome");
            Err(ReciteStatus::SaveLoadIncompatibility)
        }
    }
}

fn level_from_abi(level: u32) -> Option<ResumeLevel> {
    Some(match level {
        RECITE_RESUME_LEVEL_EXACT => ResumeLevel::Exact,
        RECITE_RESUME_LEVEL_UNCHANGED_BLOCK => ResumeLevel::UnchangedBlock,
        RECITE_RESUME_LEVEL_TEXT_EDITED => ResumeLevel::TextEdited,
        RECITE_RESUME_LEVEL_RELOCATED => ResumeLevel::Relocated,
        _ => return None,
    })
}
