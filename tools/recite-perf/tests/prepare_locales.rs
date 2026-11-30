use std::fs;
use std::process::Command;

#[test]
fn control_catalog_adapter_passes_string_locales_before_locale_ids() {
    for typed in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("candidate");
        let control = directory.path().join("control");
        let catalog = "tools/recite-perf/benches/support/catalog.rs";
        let authoring = "tools/recite-perf/benches/authoring.rs";
        let owner = "crates/recite-core/src/locale_id.rs";
        let insert = "c.insert(&locale, &format!(\"line_{i}\"), x);\n";
        let import = "c.import_po(&input.locale, \"incoming.po\", &input.po);\n";
        for root in [&candidate, &control] {
            fs::create_dir_all(root.join(catalog).parent().unwrap()).unwrap();
            fs::write(
                root.join("Cargo.toml"),
                "[workspace.dependencies]\ntoml_edit = '0.24'\n",
            )
            .unwrap();
            fs::write(root.join(catalog), insert).unwrap();
            fs::write(root.join(authoring), import).unwrap();
        }
        if typed {
            fs::create_dir_all(control.join(owner).parent().unwrap()).unwrap();
            fs::write(control.join(owner), "").unwrap();
        }
        let (expected_insert, expected_import) = if typed {
            (insert, import)
        } else {
            (
                "c.insert(locale.as_str(), &format!(\"line_{i}\"), x);\n",
                "c.import_po(input.locale.as_str(), \"incoming.po\", &input.po);\n",
            )
        };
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
            assert_eq!(fs::read_to_string(candidate.join(catalog)).unwrap(), insert);
            assert_eq!(
                fs::read_to_string(control.join(catalog)).unwrap(),
                expected_insert
            );
            assert_eq!(
                fs::read_to_string(control.join(authoring)).unwrap(),
                expected_import
            );
        }
    }
}
