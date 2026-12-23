use std::ffi::{CStr, c_char};

use recite_adapter::host_output::HostReloadReport;
use recite_adapter::{LoadedDialogue, ReloadOutcome, ReloadRequest};
use recite_core::LineId;

use super::{driver_failure, locale_resolution};
use crate::asset::lock_assets;
use crate::buffer::{ReciteBuffer, recite_buffer_free};
use crate::condition::FfiContext;
use crate::error::{ReciteStatus, set_last_error};
use crate::handle::{AssetHandle, SessionHandle};
use crate::output::{encode_batch, encode_batch_output};

/// Continues a running session from the same line using a rebuilt revision of its asset.
///
/// `shown_line_ids` holds the `shown_line_count` line IDs the host is showing, each a UTF-8
/// NUL-terminated string. It may be null when the count is zero.
///
/// On success, `*report_out` receives a MessagePack named-map report whose `outcome` is
/// `unchanged`, `reloaded` or `fallback`. For `reloaded`, `*batch_out` receives those lines and the
/// waiting prompt as they read now: replace the text of the same IDs. Effects are never emitted
/// again. Otherwise `*batch_out` is empty and the session keeps playing the revision it had, as it
/// does when the call fails. Free both buffers with `recite_buffer_free`.
///
/// # Safety
/// Both output pointers must be valid and non-null. `shown_line_ids` must be valid for
/// `shown_line_count` pointers, each to a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recite_session_reload(
    session_handle: u64,
    asset_handle: u64,
    shown_line_ids: *const *const c_char,
    shown_line_count: usize,
    report_out: *mut ReciteBuffer,
    batch_out: *mut ReciteBuffer,
) -> ReciteStatus {
    crate::boundary::contain_panics(|| {
        let session_handle = SessionHandle::from_abi(session_handle);
        let asset_handle = AssetHandle::from_abi(asset_handle);
        if report_out.is_null() || batch_out.is_null() {
            set_last_error("null pointer argument");
            return ReciteStatus::Validation;
        }
        let shown_lines = match unsafe { parse_line_ids(shown_line_ids, shown_line_count) } {
            Ok(lines) => lines,
            Err(message) => {
                set_last_error(&message);
                return ReciteStatus::Validation;
            }
        };
        match reload(session_handle, asset_handle, &shown_lines) {
            Ok((report, batch)) => {
                unsafe {
                    *report_out = report;
                    *batch_out = batch;
                }
                ReciteStatus::Ok
            }
            Err(status) => status,
        }
    })
}

fn reload(
    session_handle: SessionHandle,
    asset_handle: AssetHandle,
    shown_lines: &[LineId],
) -> Result<(ReciteBuffer, ReciteBuffer), ReciteStatus> {
    let Some(dialogue) = lock_assets().get(&asset_handle).cloned() else {
        set_last_error("unknown asset handle");
        return Err(ReciteStatus::InvalidHandle);
    };
    let asset = LoadedDialogue::from_shared(dialogue).map_err(|error| {
        set_last_error(&error.to_string());
        ReciteStatus::from(error)
    })?;
    let mut guard = super::lock_sessions()?;
    let Some(ffi_session) = guard.get_mut(&session_handle) else {
        set_last_error("unknown session handle");
        return Err(ReciteStatus::InvalidHandle);
    };
    super::ensure_session_thread(ffi_session)?;

    let context = FfiContext {
        handlers: &ffi_session.handlers,
    };
    let resolution = locale_resolution(
        &ffi_session.interpolation_values,
        ffi_session.locale_source.provider(),
        ffi_session.locale_variant.as_deref(),
    );
    let mut request = ReloadRequest::new(&asset);
    request.shown_lines = shown_lines;
    let outcome = ffi_session
        .driver
        .reload_with(request, &context, resolution, |events| {
            encode_batch_output(events, encode_batch)
        })
        .map_err(|error| {
            let (status, message) = driver_failure(error);
            set_last_error(&message);
            status
        })?;
    let report = rmp_serde::to_vec_named(&HostReloadReport::new(&outcome));
    let mut batch = match outcome {
        ReloadOutcome::Reloaded { output, .. } => output,
        _ => ReciteBuffer::null(),
    };
    match report {
        Ok(report) => Ok((ReciteBuffer::from_bytes(report), batch)),
        Err(error) => {
            unsafe { recite_buffer_free(&raw mut batch) };
            set_last_error(&format!("failed to encode reload report: {error}"));
            Err(ReciteStatus::DialogueFault)
        }
    }
}

unsafe fn parse_line_ids(ids: *const *const c_char, count: usize) -> Result<Vec<LineId>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    if ids.is_null() || count > isize::MAX as usize / size_of::<*const c_char>() {
        return Err("shown line IDs are null or too many".to_owned());
    }
    unsafe { std::slice::from_raw_parts(ids, count) }
        .iter()
        .map(|id| {
            if id.is_null() {
                return Err("shown line ID is null".to_owned());
            }
            let id = unsafe { CStr::from_ptr(*id) }
                .to_str()
                .map_err(|_| "shown line ID is not valid UTF-8".to_owned())?;
            LineId::new(id).map_err(|error| error.to_string())
        })
        .collect()
}
