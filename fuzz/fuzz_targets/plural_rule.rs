//! Untrusted gettext `Plural-Forms` values from translator PO headers: validating and evaluating
//! never panic, and a rule that validates selects an in-range arm for every non-negative count.

#![no_main]

use libfuzzer_sys::fuzz_target;
use recite_core::po::{evaluate_plural_form, validate_plural_rule};

/// Arm boundaries of common gettext rules, plus the extremes of the count range.
const COUNTS: [i64; 18] = [
    0,
    1,
    2,
    3,
    4,
    5,
    10,
    11,
    12,
    20,
    21,
    22,
    100,
    101,
    111,
    1_000_001,
    2_147_483_647,
    i64::MAX,
];

fuzz_target!(|data: &[u8]| {
    let Ok(header) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(nplurals) = validate_plural_rule(header) else {
        for count in COUNTS {
            let _ = evaluate_plural_form(header, count);
        }
        return;
    };
    for count in COUNTS {
        let arm = evaluate_plural_form(header, count)
            .unwrap_or_else(|error| panic!("a validated rule evaluates {count}: {error}"));
        assert!(arm < nplurals, "arm {arm} of {nplurals} for {count}");
    }
    assert!(
        evaluate_plural_form(header, -1).is_err(),
        "negative counts are rejected"
    );
});
