//! Checking a project's fixtures without running them, one for each scene.
use std::fmt::Write as _;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CancellationToken, FixtureSource, SavedDocument,
};
use recite_core::project::{ProjectManifest, ProjectScene};
use recite_core::{Diagnostic, DocumentKey};

const BLOCKS: usize = 4;

pub(super) struct Input {
    kernel: AuthoringKernel,
    scenes: Vec<ProjectScene>,
    fixtures: Vec<String>,
}

/// Each fixture plays its scene through, then lists a misspelt choice and one of the next scene's.
pub(super) fn prepare(scenes: usize) -> Input {
    let mut documents = Vec::new();
    let mut manifest = String::from("format_version = 1\n");
    let mut fixtures = Vec::new();
    for scene in 0..scenes {
        let mut source = String::new();
        let mut listed = String::new();
        for block in 0..BLOCKS {
            let next = if block + 1 == BLOCKS {
                "END".to_owned()
            } else {
                format!("s{scene}_b{}", block + 1)
            };
            let _ = write!(
                source,
                ":: s{scene}_b{block}\n> @s{scene}_b{block}_ask\n  Which way?\n  ? @s{scene}_b{block}_on\n    On.\n    -> {next}\n  ? @s{scene}_b{block}_out\n    Out.\n    -> END\n"
            );
            let _ = write!(listed, "\"s{scene}_b{block}_on\", ");
        }
        let _ = write!(
            manifest,
            "[[scenes]]\nid = \"scene_{scene}\"\nasset = \"scenes.recitec\"\nblock = \"s{scene}_b0\"\n"
        );
        let elsewhere = (scene + 1) % scenes;
        fixtures.push(format!(
            "[dialogue]\nscene = \"scene_{scene}\"\nchoices = [{listed}\"s{scene}_b0_om\", \"s{elsewhere}_b0_on\"]\n"
        ));
        let key = DocumentKey::new(format!("scene_{scene}.recite"))
            .unwrap_or_else(|error| panic!("key: {error}"));
        documents.push(SavedDocument::new(key, source));
    }
    let mut kernel = AuthoringKernel::new();
    let generation = kernel.snapshot().generation();
    kernel
        .apply(AuthoringRequest::new(generation, documents, []))
        .unwrap_or_else(|error| panic!("dialogue: {error}"));
    let scenes = ProjectManifest::load_str("recite.project.toml", &manifest)
        .manifest
        .unwrap_or_else(|| panic!("manifest"))
        .scenes;
    Input {
        kernel,
        scenes,
        fixtures,
    }
}

pub(super) fn run(input: Input) -> (Input, Vec<Diagnostic>) {
    let control = CancellationToken::new();
    let dialogue = input.kernel.snapshot().query(&control);
    let mut checker = dialogue
        .fixture_checker()
        .unwrap_or_else(|| panic!("complete dialogue"));
    let mut found = Vec::new();
    for text in &input.fixtures {
        let fixture = FixtureSource::read(text.as_str());
        found.extend(checker.check("fixture.toml", &fixture, fixture.scene_in(&input.scenes)));
    }
    drop(checker);
    (input, found)
}

pub(super) fn validate((input, found): (Input, Vec<Diagnostic>)) {
    let codes = found
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        codes,
        ["RECITE_PROJECT009", "RECITE_PROJECT010"].repeat(input.fixtures.len())
    );
}
