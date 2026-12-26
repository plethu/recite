#![cfg(test)]

//! Checking a document again after an edit.

use std::sync::{Arc, Mutex};

use recite_parser::ProseText;
use recite_prose::{
    EngineFinding, ProseChecker, ProseDocuments, ProseEngine, ProseFindingKind, ProseSettings,
};

/// Flags `bad`, and `{` where it is not part of a placeholder, and records each text it is given.
struct Recording(Arc<Mutex<Vec<String>>>);

impl ProseEngine for Recording {
    fn check(&mut self, text: &ProseText) -> Vec<EngineFinding> {
        self.0.lock().expect("log").push(text.as_str().to_owned());
        ["bad", "{"]
            .into_iter()
            .flat_map(|needle| text.as_str().match_indices(needle))
            .map(|(start, needle)| start..start + needle.len())
            .filter(|range| !text.overlaps_placeholder(range.clone()))
            .map(|range| EngineFinding {
                kind: ProseFindingKind::Grammar,
                rule: "Scripted".to_owned(),
                message: "scripted".to_owned(),
                range: range.clone(),
                suggestions: vec![(range, "good".to_owned())],
            })
            .collect()
    }
}

struct Editing {
    documents: ProseDocuments,
    checker: Arc<Mutex<ProseChecker>>,
    log: Arc<Mutex<Vec<String>>>,
}

impl Editing {
    fn new() -> Self {
        let log = Arc::default();
        Self {
            documents: ProseDocuments::default(),
            checker: checker(&log),
            log,
        }
    }

    /// Checks `source`, compares its findings with a new checker's, and returns the texts that
    /// went to the engine.
    fn checked(&mut self, source: &str) -> Vec<String> {
        let found = self.documents.check("a", "a.recite", source, &self.checker);
        let fresh = checker(&Arc::default())
            .lock()
            .expect("checker")
            .check("a.recite", source);
        assert_eq!(*found, *fresh, "{source}");
        std::mem::take(&mut *self.log.lock().expect("log"))
    }
}

fn checker(log: &Arc<Mutex<Vec<String>>>) -> Arc<Mutex<ProseChecker>> {
    Arc::new(Mutex::new(ProseChecker::with_engine(
        ProseSettings::default(),
        Box::new(Recording(log.clone())),
    )))
}

fn scene(lines: &[&str]) -> String {
    lines
        .iter()
        .enumerate()
        .fold(":: start default\n".to_owned(), |scene, (index, line)| {
            scene + "> @line_" + &index.to_string() + "\n  " + line + "\n"
        })
}

#[test]
fn an_edit_checks_only_the_passages_it_changes() {
    let mut editing = Editing::new();
    assert_eq!(
        editing.checked(&scene(&["one bad", "two"])),
        ["one bad", "two"]
    );
    assert_eq!(editing.checked(&scene(&["one bad", "two"])), [""; 0]);
    assert_eq!(
        editing.checked(&scene(&["one bad", "two bad"])),
        ["two bad"]
    );
    // Findings move with their passage, and a repeated one is checked once.
    assert_eq!(
        editing.checked(&scene(&["new", "new", "one bad", "two bad", "one bad"])),
        ["new"]
    );
}

#[test]
fn a_passage_the_document_no_longer_has_is_forgotten() {
    let mut editing = Editing::new();
    editing.checked(&scene(&["one", "two"]));
    editing.checked(&scene(&["one"]));
    assert_eq!(editing.checked(&scene(&["one", "two"])), ["two"]);
}

#[test]
fn an_escaped_brace_is_not_the_placeholder_it_looks_like() {
    let mut editing = Editing::new();
    editing.checked(&scene(&["take {it}"]));
    assert_eq!(editing.checked(&scene(&[r"take \{it}"])), ["take {it}"]);
}

#[test]
fn another_checker_starts_afresh() {
    let mut editing = Editing::new();
    let source = scene(&["one bad"]);
    editing.checked(&source);
    editing.checker = checker(&editing.log);
    assert_eq!(editing.checked(&source), ["one bad"]);
}
