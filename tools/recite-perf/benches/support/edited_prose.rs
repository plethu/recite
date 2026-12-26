//! Prose checks after one line of an open document changes, as editors run them.
use std::sync::{Arc, Mutex};

use recite_prose::{ProseChecker, ProseDocuments, ProseFinding};

use super::prose::{MISSPELT, scene, sentence, warmed_checker};

const PATH: &str = "edited.recite";
/// Every eighth line has the misspelling.
const MISSPELT_EVERY: usize = 8;
/// Longer documents repeat these, so setup under Valgrind stays short.
const DISTINCT_LINES: usize = 200;

pub(super) struct Input {
    documents: ProseDocuments,
    checker: Arc<Mutex<ProseChecker>>,
    edited: String,
    misspelt_lines: usize,
}

fn misspelt(index: usize) -> String {
    format!("{} Nobody {MISSPELT} them.", sentence(index, None, None))
}

/// A document already checked, and its text with a misspelling added to the middle line.
pub(super) fn one_line(lines: usize) -> Input {
    let mut texts: Vec<String> = (0..lines)
        .map(|line| {
            let index = line % DISTINCT_LINES;
            if index.is_multiple_of(MISSPELT_EVERY) {
                misspelt(index)
            } else {
                sentence(index, None, None)
            }
        })
        .collect();
    let checker = Arc::new(Mutex::new(warmed_checker()));
    let mut documents = ProseDocuments::default();
    let found = documents.check(PATH, PATH, &scene(texts.clone()), &checker);
    assert_eq!(found.len(), lines.div_ceil(MISSPELT_EVERY), "{found:?}");
    let middle = lines / 2 + 1;
    texts[middle] = misspelt(middle);
    Input {
        documents,
        checker,
        edited: scene(texts),
        misspelt_lines: found.len() + 1,
    }
}

pub(super) fn check(mut input: Input) -> (Input, Arc<[ProseFinding]>) {
    let found = input
        .documents
        .check(PATH, PATH, &input.edited, &input.checker);
    (input, found)
}

pub(super) fn validate((input, found): (Input, Arc<[ProseFinding]>)) {
    assert_eq!(found.len(), input.misspelt_lines, "{found:?}");
    for finding in found.iter() {
        assert_eq!(input.edited[finding.range.clone()], *MISSPELT);
    }
}
