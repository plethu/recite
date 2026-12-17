//! Choice availability and plural resolutions became enums with #347; earlier
//! controls expose them as flat records whose fields the harness reads directly.
use std::fs;
use std::path::Path;

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let owner = control.join("crates/recite-runtime/src/event.rs");
    let harness = control.join("crates/recite-benchmarks/src");
    if !harness.join("preview_hash_plural.rs").is_file()
        || !owner.is_file()
        || fs::read_to_string(&owner)?.contains("pub enum ChoiceAvailability {")
    {
        return Ok(());
    }
    let availability = [
        (
            "availability.is_available())",
            "availability.is_available)",
            2,
        ),
        (
            "availability.primary_reason())",
            "availability.primary_reason.as_ref())",
            2,
        ),
        (
            "availability.reason_tree())",
            "availability.reason_tree.as_ref())",
            2,
        ),
    ];
    rewrite_harness(
        &harness.join("preview_hash_dialogue.rs"),
        &availability,
        "choice availability hash",
    )?;
    rewrite_harness(
        &harness.join("preview_shape.rs"),
        &[
            (
                "availability.primary_reason() {",
                "availability.primary_reason {",
                1,
            ),
            (
                "availability.reason_tree() {",
                "availability.reason_tree {",
                1,
            ),
            ("= &plural.resolution.attempts;", "= &plural.attempts;", 1),
        ],
        "preview trace shape",
    )?;
    rewrite_harness(
        &harness.join("preview_hash_dialogue_errors.rs"),
        &[(CONVERSION_ERROR_MATCH, HISTORICAL_CONVERSION_ERROR_MATCH, 1)],
        "available choice conversion error",
    )?;
    rewrite_harness(
        &harness.join("catalog.rs"),
        &[(
            "            translation: None,\n",
            "            template: None,
            selected_arm: None,
            matched_locale: None,
            matched_context: None,
            matched_key: None,
",
            1,
        )],
        "catalog plural resolution",
    )?;
    rewrite_harness(
        &harness.join("preview_hash_plural.rs"),
        &[
            (
                "    selected_arm: usize,\n) {",
                "    _selected_arm: usize,\n) {",
                1,
            ),
            (PLURAL_OUTCOME_HASH, HISTORICAL_PLURAL_OUTCOME_HASH, 1),
        ],
        "plural resolution hash",
    )?;
    rewrite_harness(
        &control.join("tools/recite-perf/benches/support/bound_text.rs"),
        &[
            (
                "availability.is_available());",
                "availability.is_available);",
                2,
            ),
            (
                "availability.reason_tree()\n    else {",
                "availability.reason_tree.as_ref()\n    else {",
                1,
            ),
            (
                "availability.primary_reason().is_none());",
                "availability.primary_reason.is_none());",
                1,
            ),
            (
                "availability.reason_tree().is_none());",
                "availability.reason_tree.is_none());",
                1,
            ),
        ],
        "bound text choice availability",
    )
}

const CONVERSION_ERROR_MATCH: &str = "    match error {
        recite_runtime::snapshot::DialogueSessionSnapshotConversionError::InvalidAvailabilityReasonId {";
const HISTORICAL_CONVERSION_ERROR_MATCH: &str = "    match error {
        recite_runtime::snapshot::DialogueSessionSnapshotConversionError::AvailableChoiceHasReasons => tag(hasher, 1),
        recite_runtime::snapshot::DialogueSessionSnapshotConversionError::InvalidAvailabilityReasonId {";

const PLURAL_OUTCOME_HASH: &str = "    let outcome = &resolution.outcome;
    let matched = outcome.matched();
    hash_optional_text(hasher, matched.map(|matched| matched.locale.as_str()));
    hash_optional_text(hasher, matched.map(|matched| matched.context.as_str()));
    hash_optional_text(hasher, matched.map(|matched| matched.key.as_str()));
    hash_optional_u64(
        hasher,
        outcome.matched_arm(selected_arm).map(|arm| arm as u64),
    );
    hash_optional_u64(
        hasher,
        outcome
            .source_fallback_arm(selected_arm)
            .map(|arm| arm as u64),
    );
    tag(
        hasher,
        match outcome {
            DialoguePluralResolutionOutcome::Translated { .. } => 0,";
const HISTORICAL_PLURAL_OUTCOME_HASH: &str =
    "    hash_optional_text(hasher, resolution.matched_locale.as_deref());
    hash_optional_text(hasher, resolution.matched_context.as_deref());
    hash_optional_text(hasher, resolution.matched_key.as_deref());
    hash_optional_u64(hasher, resolution.matched_arm.map(|arm| arm as u64));
    hash_optional_u64(hasher, resolution.source_fallback_arm.map(|arm| arm as u64));
    tag(
        hasher,
        match resolution.outcome {
            DialoguePluralResolutionOutcome::Translated => 0,";
