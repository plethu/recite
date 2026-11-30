use std::cell::Cell;
use std::ffi::CStr;
use std::panic::catch_unwind;
use std::sync::{Mutex, PoisonError};

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId};

use crate::{
    ReciteBuffer, ReciteStatus, recite_asset_free, recite_asset_info, recite_asset_load,
    recite_buffer_free, recite_catalog_create, recite_catalog_free, recite_last_error_message,
    recite_session_free, recite_session_snapshot, recite_session_start,
};

/// Serializes tests that use sessions: poisoning the registry discards every session in the
/// process, which `cargo test` shares between tests.
static SESSION_TESTS: Mutex<()> = Mutex::new(());

thread_local! {
    /// Boundary entries on this thread until the injected panic; zero injects none.
    static PANIC_COUNTDOWN: Cell<u32> = const { Cell::new(0) };
}

/// Panics inside the boundary entry that the countdown reaches, once.
pub(super) fn panic_if_injected() {
    match PANIC_COUNTDOWN.get() {
        0 => {}
        1 => {
            PANIC_COUNTDOWN.set(0);
            panic!("injected fault");
        }
        remaining => PANIC_COUNTDOWN.set(remaining - 1),
    }
}

/// Panics in the next exported call on this thread.
fn inject_panic() {
    inject_panic_at(1);
}

/// Panics in the `entry`th boundary entry on this thread, counting calls Recite makes itself.
fn inject_panic_at(entry: u32) {
    PANIC_COUNTDOWN.set(entry);
}

fn asset_handle() -> u64 {
    let report = compile_inputs(
        [CompileInput::new(
            "main.recite",
            ":: start default\n> @s96sqwp\n  Hello.\n-> END\n",
        )],
        CompileOptions::new(
            CompilerVersion::new("0.0.1").expect("version"),
            CompiledAssetId::new("boundary").expect("asset ID"),
            SourceMapId::new("boundary.map").expect("source map ID"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compiles");
    let bytes = report
        .asset
        .expect("valid source emits an asset")
        .messagepack;
    let mut handle = 0;
    let status = unsafe { recite_asset_load(bytes.as_ptr(), bytes.len(), &raw mut handle) };
    assert_eq!(status, ReciteStatus::Ok);
    handle
}

fn snapshot_status(session: u64) -> ReciteStatus {
    let mut buffer = ReciteBuffer::null();
    let status = unsafe { recite_session_snapshot(session, &raw mut buffer) };
    unsafe { recite_buffer_free(&raw mut buffer) };
    status
}

fn last_error() -> String {
    unsafe { CStr::from_ptr(recite_last_error_message()) }
        .to_string_lossy()
        .into_owned()
}

#[test]
fn panicking_status_call_returns_internal_fault_and_later_calls_work() {
    let mut handle = 0;
    inject_panic();
    let status = unsafe { recite_catalog_create(&raw mut handle) };
    assert_eq!(status, ReciteStatus::InternalFault);
    assert_eq!(last_error(), "internal Recite fault: injected fault");
    assert_eq!(handle, 0, "a contained panic publishes no handle");

    let status = unsafe { recite_catalog_create(&raw mut handle) };
    assert_eq!(status, ReciteStatus::Ok);
    assert_ne!(handle, 0);
    recite_catalog_free(handle);
}

#[test]
fn panicking_free_reports_through_the_last_error() {
    inject_panic();
    recite_asset_free(u64::MAX);
    assert_eq!(last_error(), "internal Recite fault: injected fault");
}

#[test]
fn panicking_last_error_lookup_returns_the_empty_message() {
    inject_panic();
    let message = recite_last_error_message();
    assert!(!message.is_null());
    assert_eq!(unsafe { CStr::from_ptr(message) }.to_bytes(), b"");
}

#[test]
fn poisoned_asset_registry_recovers() {
    let poisoner = std::thread::spawn(|| {
        let _guard = crate::asset::lock_assets();
        panic!("poison the asset registry");
    });
    assert!(poisoner.join().is_err(), "the poisoning thread panics");
    assert!(crate::asset::assets().is_poisoned());

    let mut info = crate::ReciteBuffer::null();
    let status = unsafe { recite_asset_info(u64::MAX, &raw mut info) };
    assert_eq!(status, ReciteStatus::InvalidHandle);
    recite_asset_free(u64::MAX);
}

#[test]
fn nested_call_panic_keeps_its_message_and_publishes_no_session() {
    let _sessions = SESSION_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
    let asset = asset_handle();
    let mut first = 0;
    let mut batch = ReciteBuffer::null();
    let status = unsafe {
        recite_session_start(
            asset,
            std::ptr::null(),
            std::ptr::null(),
            &raw mut first,
            &raw mut batch,
        )
    };
    assert_eq!(status, ReciteStatus::Ok);
    unsafe { recite_buffer_free(&raw mut batch) };

    // Start enters the boundary, then create, then begin, which panics.
    inject_panic_at(3);
    let mut second = 0;
    let status = unsafe {
        recite_session_start(
            asset,
            std::ptr::null(),
            std::ptr::null(),
            &raw mut second,
            &raw mut batch,
        )
    };
    assert_eq!(status, ReciteStatus::InternalFault);
    assert_eq!(last_error(), "internal Recite fault: injected fault");
    assert_eq!(second, 0, "a failed start publishes no handle");

    assert_eq!(
        snapshot_status(first),
        ReciteStatus::Ok,
        "other sessions are unaffected"
    );
    recite_session_free(first);
    recite_asset_free(asset);
}

#[test]
fn panic_holding_the_session_registry_leaves_no_reentry_guard() {
    let _sessions = SESSION_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
    let panicked = catch_unwind(|| {
        let _registry = crate::session::lock_sessions();
        panic!("poison the session registry");
    });
    assert!(panicked.is_err(), "the closure panics");

    assert_eq!(snapshot_status(u64::MAX), ReciteStatus::InternalFault);
    assert_eq!(
        last_error(),
        "every session was discarded after an internal fault"
    );
    assert_eq!(snapshot_status(u64::MAX), ReciteStatus::InvalidHandle);
}

#[test]
fn poisoned_catalogue_registry_recovers() {
    let panicked = catch_unwind(|| {
        let _registry = crate::catalog::lock_catalogs();
        panic!("poison the catalogue registry");
    });
    assert!(panicked.is_err(), "the closure panics");

    let mut handle = 0;
    let status = unsafe { recite_catalog_create(&raw mut handle) };
    assert_eq!(status, ReciteStatus::Ok);
    recite_catalog_free(handle);
}
