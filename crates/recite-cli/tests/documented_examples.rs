#![cfg(test)]

use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

fn blocks(document: &str, language: &str) -> Vec<String> {
    let fence = format!("```{language}\n");
    document
        .split(&fence)
        .skip(1)
        .map(|part| {
            part.split_once("\n```")
                .expect("closed example fence")
                .0
                .to_owned()
                + "\n"
        })
        .collect()
}

fn page(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs-site/src/content/docs")
            .join(name),
    )
    .expect("maintained documentation page")
}

/// First Scene walks a newcomer through `recite new`; every script and output it shows must be what
/// Recite writes and prints, so the guide and the scaffold cannot drift apart.
#[test]
fn first_scene_walkthrough_matches_what_recite_does() {
    let document = page("getting-started/first-scene.md");
    let outputs = blocks(&document, "text");
    assert_eq!(
        outputs.len(),
        5,
        "new, validate, id assign, run and coverage"
    );
    let scripts = blocks(&document, "recite");
    assert_eq!(
        scripts.len(),
        2,
        "the generated scene and the line added to it"
    );
    let fixtures = blocks(&document, "toml");
    assert_eq!(fixtures.len(), 1);

    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).args(["new", "my-story"]))
        .assert_success()
        .assert_stderr(&outputs[0]);
    let project = temp.path().join("my-story");
    let scene_path = project.join("src/main.recite");
    let scene = std::fs::read_to_string(&scene_path).expect("generated scene");
    assert_eq!(
        scene, scripts[0],
        "First Scene shows the scene recite new writes"
    );
    let fixture = std::fs::read_to_string(project.join("tests/start.toml")).expect("fixture");
    assert!(
        fixture.ends_with(&fixtures[0]),
        "First Scene shows the generated fixture"
    );

    let end = scene.rfind("-> END").expect("closing divert");
    std::fs::write(
        &scene_path,
        format!("{}{}\n{}", &scene[..end], scripts[1], &scene[end..]),
    )
    .expect("add the line");
    run(recite().current_dir(&project).arg("validate"))
        .assert_failure()
        .assert_stderr_contains(outputs[1].trim_end());
    run(recite()
        .current_dir(&project)
        .args(["id", "assign", "src/main.recite"]))
    .assert_success()
    .assert_stderr(&outputs[2]);

    // The guide shows one generated ID; this run generates another.
    let edited = std::fs::read_to_string(&scene_path).expect("edited scene");
    let generated = edited
        .lines()
        .find_map(|line| {
            line.strip_prefix("> @")
                .filter(|id| !scene.contains(&format!("@{id}")))
        })
        .expect("assigned ID");
    run(recite()
        .current_dir(&project)
        .args(["compile", "-o", "build/main.recitec"]))
    .assert_success();
    let transcript = run(recite().current_dir(&project).args([
        "run",
        "build/main.recitec",
        "--fixture",
        "tests/start.toml",
    ]));
    transcript.assert_success();
    assert_eq!(
        String::from_utf8_lossy(&transcript.stdout).replace(generated, "hmjvbc8"),
        outputs[3]
    );
    run(recite()
        .current_dir(&project)
        .args(["coverage", "build/main.recitec"]))
    .assert_success()
    .assert_stdout(&outputs[4]);
}

#[test]
fn native_migration_examples_compile_without_a_game_engine() {
    let temp = TempDir::new().expect("tempdir");
    let mut checked = 0;
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs-site/src/content/docs/migration");
    let mut pages = std::fs::read_dir(directory)
        .expect("migration guides")
        .map(|entry| entry.expect("guide entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
        .collect::<Vec<_>>();
    pages.sort();
    for path in pages {
        let document = std::fs::read_to_string(path).expect("migration guide");
        for source in blocks(&document, "recite")
            .into_iter()
            .filter(|source| source.trim_start().starts_with("::"))
        {
            let path = write_file(temp.path(), &format!("migration-{checked}.recite"), &source);
            compile_project_asset(
                temp.path(),
                &path,
                &format!("migration-{checked}.recitec"),
                None,
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 4,
        "maintained native migration targets remain covered"
    );
}
