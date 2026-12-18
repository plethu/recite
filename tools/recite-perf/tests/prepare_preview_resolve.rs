use std::fs;
use std::process::Command;

const DRIVER: &str = "crates/recite-benchmarks/src/preview_driver.rs";
const SESSIONS: &str = "crates/recite-benchmarks/benches/support/sessions.rs";
const COMMANDS: &str = "crates/recite-runtime/src/preview/commands.rs";

const CURRENT_DRIVER: &str = "use recite_runtime::preview::{\n    \
    PreviewConditionResult, PreviewEvent, PreviewOutput, PreviewPrompt,\n};\n\
    Ok(preview.resolve(\n        request_id,\n        PreviewConditionResult::Value(value),\n";
const CURRENT_SESSIONS: &str = "    preview::{\n        \
    PreviewConditionResult, PreviewEvent, PreviewInputs, PreviewOptions,\n    },\n\
    Some(id) => preview.resolve(\n        id,\n        \
    PreviewConditionResult::Value(ConditionValue::Bool(true)),\n";

#[test]
fn control_preview_adapter_answers_conditions_before_resolve() {
    for resolve in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("candidate");
        let control = directory.path().join("control");
        for root in [&candidate, &control] {
            for (path, text) in [(DRIVER, CURRENT_DRIVER), (SESSIONS, CURRENT_SESSIONS)] {
                fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
                fs::write(root.join(path), text).unwrap();
            }
            fs::write(
                root.join("Cargo.toml"),
                "[workspace.dependencies]\ntoml_edit = '0.24'\n",
            )
            .unwrap();
        }
        let commands = if resolve {
            "pub fn resolve() {}"
        } else {
            "pub fn answer() {}"
        };
        fs::create_dir_all(control.join(COMMANDS).parent().unwrap()).unwrap();
        fs::write(control.join(COMMANDS), commands).unwrap();
        let expected = if resolve {
            [CURRENT_DRIVER, CURRENT_SESSIONS].map(str::to_owned)
        } else {
            [
                "use recite_runtime::preview::{\n    \
                 ConditionAnswer, PreviewEvent, PreviewOutput, PreviewPrompt,\n};\n\
                 Ok(preview.answer(\n        request_id,\n        ConditionAnswer::Value(value),\n"
                    .to_owned(),
                "    preview::{\n        \
                 ConditionAnswer, PreviewEvent, PreviewInputs, PreviewOptions,\n    },\n\
                 Some(id) => preview.answer(\n        id,\n        \
                 ConditionAnswer::Value(ConditionValue::Bool(true)),\n"
                    .to_owned(),
            ]
        };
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
            assert_eq!(
                fs::read_to_string(candidate.join(DRIVER)).unwrap(),
                CURRENT_DRIVER
            );
            for (path, text) in [DRIVER, SESSIONS].iter().zip(&expected) {
                assert_eq!(
                    &fs::read_to_string(control.join(path)).unwrap(),
                    text,
                    "{path}"
                );
            }
        }
    }
}
