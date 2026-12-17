//! Checking files on as many threads as their amount of prose repays.
//!
//! A checker is not shared between threads, so each worker builds its own for every project it
//! reaches, from settings whose dictionaries were read once.

use std::collections::BTreeMap;

use recite_compiler::authoring::{FanOut, map_in_order_with};
use recite_prose::{ProseChecker, ProseFinding};

use super::{Input, ProjectKey, SpellingFix};
use crate::error::CliError;
use crate::fs::display_path;

/// Each worker's checker keeps caches that grow with the prose it checks, so the cap bounds
/// memory.
const MAX_WORKERS: usize = 4;
/// Source bytes, for each project a worker builds a checker for, that repay building it.
const BYTES_PER_CHECKER: usize = 64 * 1024;

/// What checking one file found.
pub(super) struct Checked {
    pub(super) path: String,
    pub(super) findings: Vec<ProseFinding>,
    pub(super) unambiguous: Vec<SpellingFix>,
}

/// Checks every input, across `projects` projects, and returns the results in input order. On
/// failure it returns the error for the earliest input that failed.
pub(super) fn check(inputs: &[Input<'_>], projects: usize) -> Result<Vec<Checked>, CliError> {
    let fan_out = FanOut {
        max_workers: MAX_WORKERS,
        bytes_per_worker: BYTES_PER_CHECKER * projects.max(1),
    };
    map_in_order_with(
        inputs,
        fan_out,
        |input| {
            input.file.metadata().map_or(0, |metadata| {
                usize::try_from(metadata.len()).unwrap_or(usize::MAX)
            })
        },
        |_| BTreeMap::<ProjectKey, ProseChecker>::new(),
        |checkers, input| {
            let checker = checkers
                .entry(input.project.clone())
                .or_insert_with(|| input.settings.checker());
            check_file(input, checker)
        },
    )
}

fn check_file(input: &Input<'_>, checker: &mut ProseChecker) -> Result<Checked, CliError> {
    let source = std::fs::read_to_string(input.file).map_err(|source| CliError::Read {
        path: input.file.to_owned(),
        source,
    })?;
    let path = display_path(input.file);
    let findings = checker.check(&path, &source);
    let unambiguous = findings
        .iter()
        .filter_map(|finding| SpellingFix::of(finding, input.file, &source))
        .collect();
    Ok(Checked {
        path,
        findings,
        unambiguous,
    })
}
