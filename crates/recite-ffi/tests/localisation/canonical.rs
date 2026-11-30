use std::cell::RefCell;
use std::ffi::{CStr, CString, c_void};

use super::support::*;

thread_local! {
    static QUERIED_LOCALES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static MALFORMED_RESULT: RefCell<Vec<CString>> = const { RefCell::new(Vec::new()) };
}

const PLURAL_SOURCE: &str = concat!(
    ":: start default\n",
    "> bind=(count:int=$count) @letters\n",
    "  One letter.\n",
    "  | Many letters.\n",
    "-> END\n",
);

#[test]
fn callback_receives_the_canonical_session_locale() {
    let session = plural_session("fr_ca", recording_callback);
    let mut batch = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_begin(session.handle, &raw mut batch) },
        ReciteStatus::Ok
    );
    assert_eq!(
        QUERIED_LOCALES.with(|locales| locales.borrow().clone()),
        ["fr-CA"]
    );
    unsafe { recite_buffer_free(&raw mut batch) };
}

#[test]
fn malformed_host_locale_fails_the_lookup() {
    let session = plural_session("fr-CA", malformed_locale_callback);
    let mut batch = ReciteBuffer::null();
    assert_eq!(
        unsafe { recite_session_begin(session.handle, &raw mut batch) },
        ReciteStatus::Localisation
    );
    let message = last_error();
    assert!(message.contains("`fr--CA`"), "{message}");
}

#[test]
fn malformed_session_locale_is_rejected_at_creation() {
    let bytes = compile_to_bytes(PLURAL_SOURCE);
    let mut asset = 0;
    assert_eq!(
        unsafe { recite_asset_load(bytes.as_ptr(), bytes.len(), &raw mut asset) },
        ReciteStatus::Ok
    );
    let locale = cstr("en_US.UTF-8");
    let mut session = 0;
    assert_eq!(
        unsafe {
            recite_session_create(asset, std::ptr::null(), locale.as_ptr(), &raw mut session)
        },
        ReciteStatus::Localisation
    );
    let message = last_error();
    assert_eq!(
        message,
        "invalid locale `en_US.UTF-8`; expected a BCP-47 language tag"
    );
    recite_asset_free(asset);
}

struct PluralSession {
    asset: u64,
    handle: u64,
}

impl Drop for PluralSession {
    fn drop(&mut self) {
        recite_session_free(self.handle);
        recite_asset_free(self.asset);
    }
}

fn plural_session(locale: &str, callback: ReciteLocaleFn) -> PluralSession {
    let bytes = compile_to_bytes(PLURAL_SOURCE);
    let mut asset = 0;
    assert_eq!(
        unsafe { recite_asset_load(bytes.as_ptr(), bytes.len(), &raw mut asset) },
        ReciteStatus::Ok
    );
    let count = cstr("count");
    let values = [ReciteInterpolationValue {
        name: count.as_ptr(),
        kind: ReciteInterpolationValueKind::Integer as u32,
        string_value: std::ptr::null(),
        integer_value: 2,
        float_value: 0.0,
        boolean_value: 0,
    }];
    let locale = cstr(locale);
    let mut handle = 0;
    unsafe {
        assert_eq!(
            recite_session_create(asset, std::ptr::null(), locale.as_ptr(), &raw mut handle),
            ReciteStatus::Ok
        );
        assert_eq!(
            recite_session_set_interpolation_values(handle, values.as_ptr(), values.len()),
            ReciteStatus::Ok
        );
        assert_eq!(
            recite_session_set_locale_provider(handle, Some(callback), std::ptr::null_mut()),
            ReciteStatus::Ok
        );
    }
    PluralSession { asset, handle }
}

fn last_error() -> String {
    let message = recite_last_error_message();
    assert!(!message.is_null(), "an error message is recorded");
    unsafe { CStr::from_ptr(message) }
        .to_str()
        .unwrap_or_else(|error| panic!("error message is UTF-8: {error}"))
        .to_owned()
}

fn source_fallback() -> ReciteLocaleResult {
    ReciteLocaleResult {
        ok: 1,
        text: std::ptr::null(),
        selected_arm: -1,
        matched_locale: std::ptr::null(),
        matched_context: std::ptr::null(),
        matched_key: std::ptr::null(),
        attempts: std::ptr::null(),
        attempts_len: 0,
        error_message: std::ptr::null(),
    }
}

unsafe extern "C" fn recording_callback(
    query: *const ReciteLocaleQuery,
    _userdata: *mut c_void,
) -> ReciteLocaleResult {
    let locale = unsafe { CStr::from_ptr((*query).locale) }
        .to_str()
        .unwrap_or_else(|error| panic!("query locale is UTF-8: {error}"))
        .to_owned();
    QUERIED_LOCALES.with(|locales| locales.borrow_mut().push(locale));
    source_fallback()
}

unsafe extern "C" fn malformed_locale_callback(
    _query: *const ReciteLocaleQuery,
    _userdata: *mut c_void,
) -> ReciteLocaleResult {
    MALFORMED_RESULT.with(|strings| {
        let mut strings = strings.borrow_mut();
        *strings = ["Beaucoup de lettres.", "fr--CA", "letters"]
            .into_iter()
            .map(|value| {
                CString::new(value).unwrap_or_else(|error| panic!("fixture string: {error}"))
            })
            .collect();
        ReciteLocaleResult {
            ok: 1,
            text: strings[0].as_ptr(),
            selected_arm: 1,
            matched_locale: strings[1].as_ptr(),
            matched_context: strings[2].as_ptr(),
            matched_key: strings[2].as_ptr(),
            attempts: std::ptr::null(),
            attempts_len: 0,
            error_message: std::ptr::null(),
        }
    })
}
