use std::fs;
use std::path::Path;
use std::process::Command;

const SUPPORT: &str = "tools/recite-perf/benches/support";
const LISTED: &str = "crates/recite-fixture/src/reply.rs";
const HARNESS: [&str; 2] = ["hub_fixture.rs", "change_report.rs"];

#[test]
fn a_control_that_keys_choices_by_prompt_gets_keyed_fixtures() {
    for listed in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("candidate");
        let control = directory.path().join("control");
        let current = HARNESS.map(|file| {
            fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("benches/support")
                    .join(file),
            )
            .unwrap()
        });
        for root in [&candidate, &control] {
            fs::create_dir_all(root.join(SUPPORT)).unwrap();
            for (file, text) in HARNESS.iter().zip(&current) {
                fs::write(root.join(SUPPORT).join(file), text).unwrap();
            }
            fs::write(
                root.join("Cargo.toml"),
                "[workspace.dependencies]\ntoml_edit = '0.24'\n",
            )
            .unwrap();
        }
        if listed {
            fs::create_dir_all(control.join(LISTED).parent().unwrap()).unwrap();
            fs::write(control.join(LISTED), "").unwrap();
        }
        // A second run finds the control already adapted and leaves it alone.
        for _ in 0..2 {
            let output = Command::new(env!("CARGO_BIN_EXE_recite-perf"))
                .arg("prepare")
                .arg(&candidate)
                .arg(&control)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            for (file, current) in HARNESS.iter().zip(&current) {
                let adapted = fs::read_to_string(control.join(SUPPORT).join(file)).unwrap();
                assert_eq!(adapted == *current, listed, "{file}");
                assert_eq!(adapted.contains(r"[choices]\n"), !listed, "{file}");
            }
        }
    }
}
