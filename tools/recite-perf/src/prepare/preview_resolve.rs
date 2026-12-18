//! The preview resolves a condition request with `resolve` and a `PreviewConditionResult`;
//! earlier controls answer it with `answer` and a `ConditionAnswer`.
use std::fs;
use std::path::Path;

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let owner = control.join("crates/recite-runtime/src/preview/commands.rs");
    if !owner.is_file() || fs::read_to_string(&owner)?.contains("pub fn resolve(") {
        return Ok(());
    }
    let driver = control.join("crates/recite-benchmarks/src/preview_driver.rs");
    if driver.is_file() {
        rewrite_harness(
            &driver,
            &[
                (
                    "    PreviewConditionResult, PreviewEvent, PreviewOutput,",
                    "    ConditionAnswer, PreviewEvent, PreviewOutput,",
                    1,
                ),
                ("Ok(preview.resolve(", "Ok(preview.answer(", 1),
                (
                    "PreviewConditionResult::Value(value),",
                    "ConditionAnswer::Value(value),",
                    1,
                ),
            ],
            "preview condition resolution",
        )?;
    }
    let sessions = control.join("crates/recite-benchmarks/benches/support/sessions.rs");
    if sessions.is_file() {
        rewrite_harness(
            &sessions,
            &[
                (
                    "        PreviewConditionResult, PreviewEvent, PreviewInputs,",
                    "        ConditionAnswer, PreviewEvent, PreviewInputs,",
                    1,
                ),
                (
                    "Some(id) => preview.resolve(",
                    "Some(id) => preview.answer(",
                    1,
                ),
                (
                    "PreviewConditionResult::Value(ConditionValue::Bool(true)),",
                    "ConditionAnswer::Value(ConditionValue::Bool(true)),",
                    1,
                ),
            ],
            "session preview condition resolution",
        )?;
    }
    Ok(())
}
