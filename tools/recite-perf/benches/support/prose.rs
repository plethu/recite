//! Prose checks with a checker built in setup, as clients keep one per project.
//!
//! Every checked sentence is distinct, as in a real project, so the engine's caches keyed by
//! sentence text miss. Setup warms the checker on sentences the workload never repeats.
use std::collections::BTreeSet;
use std::fmt::Write as _;

use recite_prose::{ProseChecker, ProseFinding, ProseSettings};

pub(super) struct Input {
    checker: ProseChecker,
    files: Vec<(String, String)>,
}

const SUBJECTS: [&str; 8] = [
    "The ferryman",
    "The dock master",
    "A tired gull",
    "The night watch",
    "The cook",
    "The youngest sailor",
    "The lighthouse keeper",
    "The weaver",
];
const VERBS: [&str; 8] = [
    "watched", "counted", "followed", "painted", "carried", "mended", "cleaned", "noticed",
];
const OBJECTS: [&str; 8] = [
    "the lanterns",
    "the nets",
    "the small boats",
    "the clouds",
    "the ropes",
    "the old maps",
    "the empty crates",
    "the market stalls",
];
const SETTINGS: [&str; 8] = [
    "along the quay",
    "before dawn",
    "near the breakwater",
    "after the storm",
    "beside the chapel",
    "in the rain",
    "under the bridge",
    "at the far pier",
];
/// Sentences the warm-up checks; workloads take theirs from below this.
const WARM_UP_FIRST: usize = 4000;
const LINES_PER_FILE: usize = 24;
/// Every fourth line of a file has this misspelling.
pub(super) const MISSPELT: &str = "recieved";

/// The `index`th sentence, with `subject` or `verb` in place of its own. The index chooses the
/// words left, so sentences sharing a substitute still differ.
pub(super) fn sentence(index: usize, subject: Option<&str>, verb: Option<&str>) -> String {
    let mut rest = index;
    let mut take = |words: &[&'static str; 8]| {
        let word = words[rest % 8];
        rest /= 8;
        word
    };
    let subject = subject.unwrap_or_else(|| take(&SUBJECTS));
    let verb = verb.unwrap_or_else(|| take(&VERBS));
    let object = take(&OBJECTS);
    let setting = take(&SETTINGS);
    format!("{subject} {verb} {object} {setting}.")
}

/// A scene with one line per text.
pub(super) fn scene(lines: impl IntoIterator<Item = String>) -> String {
    let mut source = String::from(":: shore default\n");
    for (line, text) in lines.into_iter().enumerate() {
        let _ = write!(source, "\n> speaker=rhea @line_{line:04}\n  {text}\n");
    }
    source
}

/// A source whose every region is plain, correctly spelt prose with no placeholders.
pub(super) fn clean(lines: usize) -> Input {
    assert!(lines <= WARM_UP_FIRST);
    let texts: BTreeSet<String> = (0..lines)
        .map(|index| sentence(index, None, None))
        .collect();
    assert_eq!(texts.len(), lines, "a line repeats");
    let source = scene(texts);
    prepared(vec![("clean.recite".to_owned(), source)])
}

/// Distinct files with placeholders, markup and misspellings, checked one after another by one
/// checker.
pub(super) fn files(count: usize) -> Input {
    assert!(count * LINES_PER_FILE <= WARM_UP_FIRST);
    let lines: Vec<Vec<String>> = (0..count)
        .map(|file| {
            (0..LINES_PER_FILE)
                .map(|line| {
                    let index = file * LINES_PER_FILE + line;
                    match line % 4 {
                        0 => sentence(index, None, None),
                        1 => sentence(index, Some("{traveller}"), None),
                        2 => format!("[slow]{}[/slow]", sentence(index, None, None)),
                        _ => sentence(index, None, Some(MISSPELT)),
                    }
                })
                .collect()
        })
        .collect();
    let distinct: BTreeSet<&String> = lines.iter().flatten().collect();
    assert_eq!(
        distinct.len(),
        count * LINES_PER_FILE,
        "a line repeats across files"
    );
    let files = lines
        .into_iter()
        .enumerate()
        .map(|(file, lines)| (format!("scene_{file:03}.recite"), scene(lines)))
        .collect();
    prepared(files)
}

fn prepared(files: Vec<(String, String)>) -> Input {
    Input {
        checker: warmed_checker(),
        files,
    }
}

/// A checker that has already checked other sentences, so the workload leaves out state the
/// engine builds on first use.
pub(super) fn warmed_checker() -> ProseChecker {
    let mut checker = ProseChecker::new(ProseSettings::default())
        .unwrap_or_else(|error| panic!("checker: {error}"));
    let warm_up =
        scene((WARM_UP_FIRST..WARM_UP_FIRST + 8).map(|index| sentence(index, None, None)));
    let warmed = checker.check("warm_up.recite", &warm_up);
    assert_eq!(warmed.len(), 0, "the warm-up has findings: {warmed:?}");
    checker
}

pub(super) fn check(mut input: Input) -> (Input, Vec<Vec<ProseFinding>>) {
    let found = input
        .files
        .iter()
        .map(|(path, source)| input.checker.check(path, source))
        .collect();
    (input, found)
}

pub(super) fn validate_clean((_, found): (Input, Vec<Vec<ProseFinding>>)) {
    assert!(
        found.iter().all(Vec::is_empty),
        "clean prose has findings: {found:?}"
    );
}

pub(super) fn validate_files((input, found): (Input, Vec<Vec<ProseFinding>>)) {
    assert_eq!(found.len(), input.files.len());
    for findings in &found {
        let texts: Vec<&str> = findings
            .iter()
            .map(|finding| finding.text.as_str())
            .collect();
        assert_eq!(texts, [MISSPELT; LINES_PER_FILE / 4], "{findings:?}");
    }
}
