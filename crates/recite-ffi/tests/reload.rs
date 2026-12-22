//! `recite_session_reload`: moving a running session onto a rebuilt asset.

use std::ffi::{CString, c_char};
use std::ptr;

use crate::support;

use support::*;

const SCENE: &str = concat!(
    ":: start default\n",
    "> @ready\n",
    "  It's ready.\n",
    "> @pay\n",
    "  How will you pay?\n",
    "? @cash\n",
    "  Cash.\n",
    "  -> END\n",
);

fn load(source: &str) -> u64 {
    let bytes = compile_to_bytes(source);
    let mut asset = 0;
    assert_eq!(
        unsafe { recite_asset_load(bytes.as_ptr(), bytes.len(), &raw mut asset) },
        ReciteStatus::Ok
    );
    asset
}

fn start(asset: u64) -> u64 {
    let mut session = 0;
    let mut batch = ReciteBuffer::null();
    assert_eq!(
        unsafe {
            recite_session_start(
                asset,
                ptr::null(),
                ptr::null(),
                &raw mut session,
                &raw mut batch,
            )
        },
        ReciteStatus::Ok
    );
    unsafe { recite_buffer_free(&raw mut batch) };
    session
}

/// The report, and the batch when there is one.
fn reload(
    session: u64,
    asset: u64,
    shown: &[&str],
) -> Result<(serde_json::Value, Option<serde_json::Value>), ReciteStatus> {
    let shown: Vec<CString> = shown.iter().map(|id| cstr(id)).collect();
    let pointers: Vec<*const c_char> = shown.iter().map(|id| id.as_ptr()).collect();
    let mut report = ReciteBuffer::null();
    let mut batch = ReciteBuffer::null();
    let status = unsafe {
        recite_session_reload(
            session,
            asset,
            pointers.as_ptr(),
            pointers.len(),
            &raw mut report,
            &raw mut batch,
        )
    };
    if status != ReciteStatus::Ok {
        assert!(report.data.is_null() && batch.data.is_null());
        return Err(status);
    }
    let decoded = (
        decode_batch(&report),
        (!batch.data.is_null()).then(|| decode_batch(&batch)),
    );
    unsafe {
        recite_buffer_free(&raw mut report);
        recite_buffer_free(&raw mut batch);
    }
    Ok(decoded)
}

#[test]
fn a_running_session_moves_and_outlives_both_asset_handles() {
    let base = load(SCENE);
    let edited = load(&SCENE.replace("It's ready.", "All done."));
    let session = start(base);

    let (report, batch) = reload(session, edited, &["ready", "pay"]).expect("reloads");
    assert_eq!(report["outcome"], "reloaded");
    assert_eq!(report["level"], "text_edited");
    let batch = batch.expect("a batch");
    assert_eq!(event_kinds(&batch), ["line", "line", "prompt"]);
    assert_eq!(batch["events"][0]["text"], "All done.");

    recite_asset_free(base);
    recite_asset_free(edited);
    let cash = cstr("cash");
    let mut chosen = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_choose(session, cash.as_ptr(), &raw mut chosen) },
        ReciteStatus::Ok
    );
    unsafe { recite_buffer_free(&raw mut chosen) };
    recite_session_free(session);
}

#[test]
fn nothing_to_move_or_nowhere_to_go_returns_a_report_alone() {
    let base = load(SCENE);
    let renamed = load(&SCENE.replace(":: start", ":: opening"));
    let session = start(base);

    let (report, batch) = reload(session, base, &[]).expect("reloads");
    assert_eq!(
        (report["outcome"].as_str(), batch),
        (Some("unchanged"), None)
    );

    let (report, batch) = reload(session, renamed, &[]).expect("reloads");
    assert_eq!(
        (report["outcome"].as_str(), batch),
        (Some("fallback"), None)
    );
    assert_eq!(report["reason"], "block_removed");
    assert_eq!(report["block_id"], "start");
    assert_eq!(report["block_available"], false);

    recite_session_free(session);
    recite_asset_free(base);
    recite_asset_free(renamed);
}

#[test]
fn bad_arguments_are_refused_and_the_session_survives() {
    let base = load(SCENE);
    let edited = load(&SCENE.replace("It's ready.", "All done."));
    let session = start(base);

    assert_eq!(
        reload(session, u64::MAX, &[]),
        Err(ReciteStatus::InvalidHandle)
    );
    assert_eq!(
        reload(u64::MAX, edited, &[]),
        Err(ReciteStatus::InvalidHandle)
    );
    assert_eq!(
        reload(session, edited, &[""]),
        Err(ReciteStatus::Validation)
    );
    let mut report = ReciteBuffer::null();
    let mut batch = ReciteBuffer::null();
    let null_id = [ptr::null::<c_char>()];
    for (ids, count) in [
        (ptr::null(), 1),
        (null_id.as_ptr(), 1),
        (null_id.as_ptr(), usize::MAX),
    ] {
        assert_eq!(
            unsafe {
                recite_session_reload(session, edited, ids, count, &raw mut report, &raw mut batch)
            },
            ReciteStatus::Validation
        );
    }
    assert_eq!(
        unsafe {
            recite_session_reload(
                session,
                edited,
                ptr::null(),
                0,
                ptr::null_mut(),
                &raw mut batch,
            )
        },
        ReciteStatus::Validation
    );
    assert_eq!(
        run_on_non_owner_thread(move || reload(session, edited, &[]).expect_err("wrong thread")),
        ReciteStatus::Validation
    );

    let (report, _) = reload(session, edited, &[]).expect("reloads");
    assert_eq!(report["outcome"], "reloaded");
    recite_session_free(session);
    recite_asset_free(base);
    recite_asset_free(edited);
}
