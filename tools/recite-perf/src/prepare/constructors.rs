//! The UI catalogue gained `load_default` and adapter start requests gained `StartRequest::new`
//! when both became non-exhaustive; earlier controls build them from their parts.
use std::fs;
use std::path::Path;

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    adapt_default_catalog(control)?;
    adapt_start_request(control)
}

fn adapt_default_catalog(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let owner = control.join("crates/recite-ui/src/catalog.rs");
    if !owner.is_file() || fs::read_to_string(&owner)?.contains("pub fn load_default(") {
        return Ok(());
    }
    let load = (
        "UiCatalog::load_default()",
        "UiCatalog::load(&UiLocale::default())",
    );
    let driver = control.join("crates/recite-lsp/src/bench_support/driver.rs");
    if driver.is_file() {
        rewrite_harness(
            &driver,
            &[
                (
                    "use recite_ui::UiCatalog;",
                    "use recite_ui::{UiCatalog, UiLocale};",
                    1,
                ),
                (load.0, load.1, 1),
            ],
            "LSP default catalogue",
        )?;
    }
    let ui = control.join("tools/recite-perf/benches/support/ui.rs");
    if ui.is_file() {
        rewrite_harness(
            &ui,
            &[
                (
                    "use recite_ui::{MsgId, UiArg, UiArgs, UiCatalog};",
                    "use recite_ui::{MsgId, UiArg, UiArgs, UiCatalog, UiLocale};",
                    1,
                ),
                (load.0, load.1, 2),
            ],
            "UI default catalogue",
        )?;
    }
    Ok(())
}

fn adapt_start_request(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let owner = control.join("crates/recite-adapter/src/driver.rs");
    let harness = control.join("tools/recite-perf/benches/support/adapter.rs");
    if !owner.is_file()
        || !harness.is_file()
        || fs::read_to_string(&owner)?.contains("impl<'a> StartRequest<'a>")
    {
        return Ok(());
    }
    rewrite_harness(
        &harness,
        &[
            (
                "use recite_runtime::{DialogueEvent, LocaleResolution};",
                "use recite_runtime::{DialogueEvent, DialogueSessionOptions, LocaleResolution};",
                1,
            ),
            (
                "StartRequest::new(&asset),",
                "StartRequest {\n                asset: &asset,\n                block_id: None,\n                options: DialogueSessionOptions::new(),\n            },",
                1,
            ),
        ],
        "adapter start request",
    )
}
