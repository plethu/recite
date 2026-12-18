use std::fs;
use std::path::Path;
use std::process::Command;

const AUTHORING: &str = "tools/recite-perf/benches/authoring.rs";
const FORMATTER: &str = "crates/recite-parser/src/format.rs";
const PRESENTATION: &str = "crates/recite-compiler/src/authoring/query/presentation.rs";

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
    for (owners, reported, gone) in [
        (
            &[][..],
            "format_document\neditor_presentation\n",
            &["format_document", "editor_presentation"][..],
        ),
        (
            &[FORMATTER][..],
            "editor_presentation\n",
            &["editor_presentation"][..],
        ),
        (&[FORMATTER, PRESENTATION][..], "", &[][..]),
    ] {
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
        for owner in owners {
            let owner = control.join(owner);
            fs::create_dir_all(owner.parent().unwrap()).unwrap();
            fs::write(owner, "").unwrap();
        }
        assert_eq!(prepare(&candidate, &control), reported);
        for _ in 0..2 {
            let adapted = fs::read_to_string(control.join(AUTHORING)).unwrap();
            for function in gone {
                assert!(
                    !adapted.contains(function),
                    "{function} left in:\n{adapted}"
                );
            }
            assert!(!gone.contains(&"format_document") || !adapted.contains("mod format;"));
            assert!(
                !gone.contains(&"editor_presentation") || !adapted.contains("mod presentation;")
            );
            if gone.is_empty() {
                assert_eq!(adapted, harness);
            }
            assert!(adapted.contains(",prose_files"), "{adapted}");
            assert!(adapted.contains("fn prose_files("), "{adapted}");
            assert!(adapted.contains("fn project_build("), "{adapted}");
            assert_eq!(
                fs::read_to_string(candidate.join(AUTHORING)).unwrap(),
                harness
            );
            prepare(&candidate, &control);
        }
    }
}
