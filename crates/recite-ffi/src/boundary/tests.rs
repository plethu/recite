use std::cell::Cell;
use std::ffi::CStr;

use crate::{
    ReciteStatus, recite_asset_free, recite_asset_info, recite_catalog_create, recite_catalog_free,
    recite_last_error_message,
};

thread_local! {
    static INJECT_PANIC: Cell<bool> = const { Cell::new(false) };
}

/// Panics inside the boundary of the next exported call on this thread, once.
pub(super) fn panic_if_injected() {
    if INJECT_PANIC.take() {
        panic!("injected fault");
    }
}

fn inject_panic() {
    INJECT_PANIC.set(true);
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
