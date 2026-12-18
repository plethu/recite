//! Formatting a long document whose every statement is badly laid out, as a first `recite fmt`
//! or format-on-save meets it. The formatter re-lowers its output to check it, so the cost covers
//! both lowerings and the comparison.
use std::fmt::Write as _;

use recite_core::{Indent, StableIdGenerator};
use recite_parser::{Formatted, format_source};

pub(super) struct Input {
    messy: String,
    canonical: String,
}

/// `blocks` beats of a line with two replies, written canonically and with four-space nesting,
/// wide gaps after markers and trailing spaces.
pub(super) fn prepare(blocks: usize) -> Input {
    let mut ids = StableIdGenerator::seeded(1);
    let mut canonical = String::new();
    let mut messy = String::new();
    for beat in 0..blocks {
        let (line, wait, leave) = (ids.next_id(), ids.next_id(), ids.next_id());
        let next = (beat + 1) % blocks;
        let _ = write!(
            canonical,
            ":: beat{beat}\n> speaker=mara @{line}\n  The courier waits by gate {beat}.\n  ? @{wait}\n    Wait a little longer.\n    -> beat{beat}\n  ? @{leave}\n    Walk on.\n    -> beat{next}\n\n"
        );
        let _ = write!(
            messy,
            "::  beat{beat}  \n>   speaker=mara   @{line}\n    The courier waits by gate {beat}.\n    ?  @{wait}  \n        Wait a little longer.\n        ->   beat{beat}\n    ?  @{leave}\n        Walk on.\n        ->  beat{next}  \n\n\n"
        );
    }
    canonical.pop();
    Input { messy, canonical }
}

pub(super) fn format(input: Input) -> (Input, Formatted) {
    let formatted = format_source("long.recite", &input.messy, Indent::default());
    let formatted = formatted.unwrap_or_else(|error| panic!("formats: {error:?}"));
    (input, formatted)
}

pub(super) fn validate((input, formatted): (Input, Formatted)) {
    assert_eq!(formatted.text(), input.canonical);
}
