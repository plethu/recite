use std::{fs, path::Path, process::Command};

const IMPORT: &str = "tools/recite-perf/benches/support/import_project.rs";
const IMPORT_SOURCE: &str = include_str!("../benches/support/import_project.rs");
const ALLOCATIONS: &str = "crates/recite-benchmarks/examples/compiler_allocations.rs";
const ALLOCATIONS_SOURCE: &str =
    include_str!("../../../crates/recite-benchmarks/examples/compiler_allocations.rs");

fn write(root: &Path, path: &str, source: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, source).unwrap();
}

#[test]
fn prepares_current_import_and_allocation_cases_for_both_codecs() {
    for flat in [false, true] {
        let fixture = tempfile::tempdir().unwrap();
        let candidate = fixture.path().join("candidate");
        let control = fixture.path().join("control");
        for root in [&candidate, &control] {
            write(
                root,
                "Cargo.toml",
                "[workspace.dependencies]\ntoml_edit = '0.24'\n",
            );
        }
        write(
            &control,
            "crates/recite-compiler/src/compile/api.rs",
            if flat {
                "pub fn asset_bytes("
            } else {
                "pub fn messagepack("
            },
        );
        // The historical tree need never have shipped the benchmark source.
        write(&control, IMPORT, IMPORT_SOURCE);
        write(&control, ALLOCATIONS, ALLOCATIONS_SOURCE);
        let prepare = || {
            Command::new(env!("CARGO_BIN_EXE_recite-perf"))
                .arg("prepare")
                .arg(&candidate)
                .arg(&control)
                .output()
                .unwrap()
        };
        for _ in 0..2 {
            let output = prepare();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.stdout.is_empty());
        }
        let import = fs::read_to_string(control.join(IMPORT)).unwrap();
        let allocations = fs::read_to_string(control.join(ALLOCATIONS)).unwrap();
        if flat {
            assert_eq!(import, IMPORT_SOURCE);
            assert_eq!(allocations, ALLOCATIONS_SOURCE);
        } else {
            assert!(import.contains("decode_compiled_dialogue_messagepack(&bytes)"));
            assert!(import.contains("CompiledDialogue::new(payload)"));
            assert!(import.contains("for index in 0..input.scenes"));
            let hash = allocations
                .find("blake3::hash(&asset.messagepack)")
                .unwrap();
            assert!(allocations.find("region.change()").unwrap() < hash);

            fs::write(
                control.join(IMPORT),
                import.replace("CompiledDialogue::new(payload)", "unexpected"),
            )
            .unwrap();
            assert!(!prepare().status.success());
        }
    }
}
