use std::fs;
use std::process::Command;

const DRIVER: &str = "crates/recite-lsp/src/bench_support/driver.rs";
const UI: &str = "tools/recite-perf/benches/support/ui.rs";
const ADAPTER: &str = "tools/recite-perf/benches/support/adapter.rs";
const CATALOG: &str = "crates/recite-ui/src/catalog.rs";
const START: &str = "crates/recite-adapter/src/driver.rs";

const CURRENT_DRIVER: &str = "use recite_ui::UiCatalog;\nlet c = UiCatalog::load_default();\n";
const CURRENT_UI: &str = "use recite_ui::{MsgId, UiArg, UiArgs, UiCatalog};\n\
    a: UiCatalog::load_default(),\nb: UiCatalog::load_default(),\n";
const CURRENT_ADAPTER: &str = "use recite_runtime::{DialogueEvent, LocaleResolution};\n\
    driver.start(\n            StartRequest::new(&asset),\n";

#[test]
fn control_constructor_adapter_builds_requests_from_parts_before_constructors() {
    for constructors in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("candidate");
        let control = directory.path().join("control");
        for root in [&candidate, &control] {
            for (path, text) in [
                (DRIVER, CURRENT_DRIVER),
                (UI, CURRENT_UI),
                (ADAPTER, CURRENT_ADAPTER),
            ] {
                fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
                fs::write(root.join(path), text).unwrap();
            }
            fs::write(
                root.join("Cargo.toml"),
                "[workspace.dependencies]\ntoml_edit = '0.24'\n",
            )
            .unwrap();
        }
        let (catalog, start) = if constructors {
            ("pub fn load_default() {}", "impl<'a> StartRequest<'a> {}")
        } else {
            ("pub fn load() {}", "pub struct StartRequest<'a> {}")
        };
        for (path, text) in [(CATALOG, catalog), (START, start)] {
            fs::create_dir_all(control.join(path).parent().unwrap()).unwrap();
            fs::write(control.join(path), text).unwrap();
        }
        // The LSP diagnostic adapter reads this owner whenever the driver exists.
        let lsp_owner = control.join("crates/recite-lsp/src/workspace/ui.rs");
        fs::create_dir_all(lsp_owner.parent().unwrap()).unwrap();
        fs::write(lsp_owner, "fn diagnostic_related_sources() {}").unwrap();
        let expected = if constructors {
            [CURRENT_DRIVER, CURRENT_UI, CURRENT_ADAPTER].map(str::to_owned)
        } else {
            [
                "use recite_ui::{UiCatalog, UiLocale};\n\
                 let c = UiCatalog::load(&UiLocale::default());\n"
                    .to_owned(),
                "use recite_ui::{MsgId, UiArg, UiArgs, UiCatalog, UiLocale};\n\
                 a: UiCatalog::load(&UiLocale::default()),\n\
                 b: UiCatalog::load(&UiLocale::default()),\n"
                    .to_owned(),
                "use recite_runtime::{DialogueEvent, DialogueSessionOptions, LocaleResolution};\n\
                 driver.start(\n            StartRequest {\n                asset: &asset,\n                \
                 block_id: None,\n                options: DialogueSessionOptions::new(),\n            },\n"
                    .to_owned(),
            ]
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
            assert_eq!(
                fs::read_to_string(candidate.join(DRIVER)).unwrap(),
                CURRENT_DRIVER
            );
            for (path, text) in [DRIVER, UI, ADAPTER].iter().zip(&expected) {
                assert_eq!(
                    &fs::read_to_string(control.join(path)).unwrap(),
                    text,
                    "{path}"
                );
            }
        }
    }
}
