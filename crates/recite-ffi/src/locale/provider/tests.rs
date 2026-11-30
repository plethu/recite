use std::ffi::{CStr, c_void};

use recite_core::LocaleId;
use recite_runtime::localisation::{LocaleMatch, LocaleProvider, PluralTranslation, TextDomain};

use super::FfiLocaleProvider;
use crate::locale::types::{ReciteLocaleQuery, ReciteLocaleResult};

/// The plural answer a test host returns; null fields stay null.
#[derive(Clone, Copy)]
struct PluralAnswer {
    text: Option<&'static CStr>,
    selected_arm: i32,
    matched: [Option<&'static CStr>; 3],
}

const MATCH: [Option<&CStr>; 3] = [Some(c"fr"), Some(c""), Some(c"rbgkhpf")];

unsafe extern "C" fn answer(
    _query: *const ReciteLocaleQuery,
    userdata: *mut c_void,
) -> ReciteLocaleResult {
    // SAFETY: each test passes a live `PluralAnswer` as userdata.
    let answer = unsafe { *userdata.cast::<PluralAnswer>() };
    let pointer = |value: Option<&CStr>| value.map_or(std::ptr::null(), CStr::as_ptr);
    ReciteLocaleResult {
        ok: 1,
        text: pointer(answer.text),
        selected_arm: answer.selected_arm,
        matched_locale: pointer(answer.matched[0]),
        matched_context: pointer(answer.matched[1]),
        matched_key: pointer(answer.matched[2]),
        attempts: std::ptr::null(),
        attempts_len: 0,
        error_message: std::ptr::null(),
    }
}

fn resolve(mut answer_data: PluralAnswer) -> Result<Option<PluralTranslation>, String> {
    let provider = FfiLocaleProvider::new(answer, (&raw mut answer_data).cast());
    provider
        .resolve_plural(
            "rbgkhpf",
            "One letter.",
            "{count} letters.",
            2,
            TextDomain::Line,
            &LocaleId::new("fr").expect("locale"),
            None,
        )
        .map(|resolution| resolution.translation)
        .map_err(|error| error.to_string())
}

#[test]
fn plural_callback_accepts_translations_and_source_fallback() {
    assert_eq!(
        resolve(PluralAnswer {
            text: Some(c"{count} lettres."),
            selected_arm: 1,
            matched: MATCH,
        }),
        Ok(Some(PluralTranslation {
            template: "{count} lettres.".to_owned(),
            selected_arm: 1,
            matched: Some(LocaleMatch::new(
                LocaleId::new("fr").expect("locale"),
                "",
                "rbgkhpf"
            )),
        }))
    );
    assert_eq!(
        resolve(PluralAnswer {
            text: None,
            selected_arm: -1,
            matched: [None; 3],
        }),
        Ok(None)
    );
}

#[test]
fn plural_callback_rejects_contradictory_results() {
    for (answer, expected) in [
        (
            PluralAnswer {
                text: Some(c"{count} lettres."),
                selected_arm: 1,
                matched: [Some(c"fr"), None, Some(c"rbgkhpf")],
            },
            "partial match",
        ),
        (
            PluralAnswer {
                text: Some(c"{count} lettres."),
                selected_arm: -1,
                matched: MATCH,
            },
            "template without a selected arm",
        ),
        (
            PluralAnswer {
                text: None,
                selected_arm: 1,
                matched: [None; 3],
            },
            "selected arm without a template",
        ),
        (
            PluralAnswer {
                text: None,
                selected_arm: -1,
                matched: MATCH,
            },
            "match without a template",
        ),
    ] {
        let error = resolve(answer).expect_err(expected);
        assert!(error.contains(expected), "{expected}: {error}");
    }
}
