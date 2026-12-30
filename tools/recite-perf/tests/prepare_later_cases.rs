use std::fs;
use std::path::Path;
use std::process::Command;

const AUTHORING: &str = "tools/recite-perf/benches/authoring.rs";
const PROSE: &str = "tools/recite-perf/benches/prose.rs";
/// Each later case's benchmark function, support module and owner, in the order `prepare` reports
/// them.
const CASES: [(&str, &str, &str); 11] = [
    (
        "format_document",
        "format",
        "crates/recite-parser/src/format.rs",
    ),
    (
        "editor_presentation",
        "presentation",
        "crates/recite-compiler/src/authoring/query/presentation.rs",
    ),
    (
        "fixture_run",
        "hub_fixture",
        "crates/recite-fixture/src/turns.rs",
    ),
    (
        "dialogue_change_report",
        "change_report",
        "crates/recite-compiler/src/authoring/coverage/reached.rs",
    ),
    (
        "dialogue_script",
        "script",
        "crates/recite-compiler/src/authoring/script/stats/loops.rs",
    ),
    (
        "untranslated_text",
        "untranslated",
        "crates/recite-compiler/src/authoring/translation.rs",
    ),
    (
        "fixture_choices",
        "fixture_check",
        "crates/recite-compiler/src/authoring/fixture/check.rs",
    ),
    (
        "scene_reach",
        "scene_paths",
        "crates/recite-compiler/src/authoring/coverage/paths.rs",
    ),
    (
        "session_reload",
        "session_moves",
        "crates/recite-adapter/src/driver/reload.rs",
    ),
    (
        "lsp_watched_files",
        "lsp_watch",
        "crates/recite-lsp/src/workspace/affected_files.rs",
    ),
    (
        "project_import",
        "import_project",
        "crates/recite-import/src/dialogue/read.rs",
    ),
];

/// Runs `prepare` and returns the cases it reports the control can't run.
fn prepare(candidate: &Path, control: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_recite-perf"))
        .arg("prepare")
        .arg(candidate)
        .arg(control)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_control_without_what_a_case_measures_leaves_that_case_out() {
    let harness =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("benches/authoring.rs"))
            .unwrap();
    // A control with the first `present` owners, as an older commit has them.
    for present in 0..=CASES.len() {
        let owners: Vec<&str> = CASES[..present].iter().map(|case| case.2).collect();
        let gone = &CASES[present..];
        let mut reported = String::new();
        for (function, _, _) in gone {
            reported.push_str(function);
            reported.push('\n');
        }
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("candidate");
        let control = directory.path().join("control");
        for root in [&candidate, &control] {
            fs::create_dir_all(root.join(AUTHORING).parent().unwrap()).unwrap();
            fs::write(root.join(AUTHORING), &harness).unwrap();
            fs::write(
                root.join("Cargo.toml"),
                "[workspace.dependencies]\ntoml_edit = '0.24'\n",
            )
            .unwrap();
        }
        for owner in &owners {
            let owner = control.join(owner);
            fs::create_dir_all(owner.parent().unwrap()).unwrap();
            fs::write(owner, "").unwrap();
        }
        assert_eq!(prepare(&candidate, &control), reported);
        for _ in 0..2 {
            let adapted = fs::read_to_string(control.join(AUTHORING)).unwrap();
            for (function, module, _) in gone {
                assert!(
                    !adapted.contains(function),
                    "{function} left in:\n{adapted}"
                );
                assert!(!adapted.contains(&format!("mod {module};")), "{adapted}");
            }
            if gone.is_empty() {
                assert_eq!(adapted, harness);
            }
            assert!(adapted.contains(",project_build"), "{adapted}");
            assert!(adapted.contains("fn project_build("), "{adapted}");
            assert_eq!(
                fs::read_to_string(candidate.join(AUTHORING)).unwrap(),
                harness
            );
            prepare(&candidate, &control);
        }
    }
}

#[test]
fn a_control_that_checks_whole_documents_leaves_out_the_edited_prose_case() {
    let harness =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("benches/prose.rs")).unwrap();
    let directory = tempfile::tempdir().unwrap();
    for (name, owned, reported) in [("old", false, "prose_edit\n"), ("new", true, "")] {
        let control = directory.path().join(name);
        fs::create_dir_all(control.join(PROSE).parent().unwrap()).unwrap();
        fs::write(control.join(PROSE), &harness).unwrap();
        fs::write(
            control.join("Cargo.toml"),
            "[workspace.dependencies]\ntoml_edit = '0.24'\n",
        )
        .unwrap();
        if owned {
            let owner = control.join("crates/recite-prose/src/documents.rs");
            fs::create_dir_all(owner.parent().unwrap()).unwrap();
            fs::write(owner, "").unwrap();
        }
        assert_eq!(prepare(&control, &control), reported);
        let adapted = fs::read_to_string(control.join(PROSE)).unwrap();
        assert_eq!(adapted.contains("prose_edit"), owned, "{adapted}");
        assert_eq!(adapted.contains("mod edited_prose;"), owned, "{adapted}");
        assert!(adapted.contains("benchmarks=prose_clean,prose_files"));
    }
}
