use std::fs;
use std::path::Path;
use std::process::Command;

const AUTHORING: &str = "tools/recite-perf/benches/authoring.rs";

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
fn control_formatter_adapter_drops_the_formatter_case_before_the_formatter() {
    let harness =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("benches/authoring.rs"))
            .unwrap();
    assert!(harness.contains("format_document"));
    for has_formatter in [false, true] {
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
        if has_formatter {
            let owner = control.join("crates/recite-parser/src/format.rs");
            fs::create_dir_all(owner.parent().unwrap()).unwrap();
            fs::write(owner, "pub fn format_source() {}").unwrap();
        }
        let reported = prepare(&candidate, &control);
        assert_eq!(
            reported,
            if has_formatter {
                ""
            } else {
                "format_document\n"
            }
        );
        for _ in 0..2 {
            prepare(&candidate, &control);
            let adapted = fs::read_to_string(control.join(AUTHORING)).unwrap();
            if has_formatter {
                assert_eq!(adapted, harness);
            } else {
                assert!(!adapted.contains("format_document"), "{adapted}");
                assert!(!adapted.contains("mod format;"), "{adapted}");
                assert!(adapted.contains(",prose_files);"), "{adapted}");
            }
            assert_eq!(
                fs::read_to_string(candidate.join(AUTHORING)).unwrap(),
                harness
            );
        }
    }
}
