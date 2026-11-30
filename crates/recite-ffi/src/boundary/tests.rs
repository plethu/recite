use std::ffi::CStr;
use std::panic::catch_unwind;
use std::sync::{Mutex, PoisonError};

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId};

use super::contain_panics;
use crate::{
    ReciteBuffer, ReciteStatus, recite_asset_free, recite_asset_info, recite_asset_load,
    recite_buffer_free, recite_catalog_create, recite_catalog_free, recite_last_error_message,
    recite_session_free, recite_session_snapshot, recite_session_start,
};

/// Serializes tests that use sessions: poisoning the registry discards every session in the
/// process, which `cargo test` shares between tests.
///
/// Exported functions are not given an injected panic: each one's whole body is the
/// `contain_panics` call (the `rust-ffi-panic-boundary` rule), so these tests drive it directly.
static SESSION_TESTS: Mutex<()> = Mutex::new(());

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
fn panicking_status_body_returns_internal_fault_and_later_calls_work() {
    let status = contain_panics(|| -> ReciteStatus { panic!("injected fault") });
    assert_eq!(status, ReciteStatus::InternalFault);
    assert_eq!(last_error(), "internal Recite fault: injected fault");

    let mut handle = 0;
    let status = unsafe { recite_catalog_create(&raw mut handle) };
    assert_eq!(status, ReciteStatus::Ok);
    recite_catalog_free(handle);
}

#[test]
fn panicking_free_body_reports_through_the_last_error() {
    let detail = String::from("formatted fault");
    contain_panics(|| -> () { panic!("{detail}") });
    assert_eq!(last_error(), "internal Recite fault: formatted fault");
}

#[test]
fn panicking_last_error_body_returns_the_empty_message() {
    let message = contain_panics(|| -> *const std::ffi::c_char { panic!("injected fault") });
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
fn panic_holding_the_session_registry_discards_sessions_once() {
    let _sessions = SESSION_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
    let asset = asset_handle();
    let mut session = 0;
    let mut batch = ReciteBuffer::null();
    let status = unsafe {
        recite_session_start(
            asset,
            std::ptr::null(),
            std::ptr::null(),
            &raw mut session,
            &raw mut batch,
        )
    };
    assert_eq!(status, ReciteStatus::Ok);
    unsafe { recite_buffer_free(&raw mut batch) };

    let panicked = catch_unwind(|| {
        let _registry = crate::session::lock_sessions();
        panic!("poison the session registry");
    });
    assert!(panicked.is_err(), "the closure panics");

    // The guard's drop cleared the re-entry flag, so this is not refused as re-entry.
    assert_eq!(snapshot_status(session), ReciteStatus::InternalFault);
    assert_eq!(
        last_error(),
        "every session was discarded after an internal fault"
    );
    assert_eq!(snapshot_status(session), ReciteStatus::InvalidHandle);
    recite_session_free(session);
    recite_asset_free(asset);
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
