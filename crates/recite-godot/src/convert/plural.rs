use godot::builtin::{VarArray, VarDictionary, Variant};
use godot::prelude::ToGodot;

use recite_runtime::{
    DialoguePlural, DialoguePluralResolutionOutcome,
    localisation::{PluralResolutionAttempt, PluralResolutionOutcome},
};

use super::core::set_variant;

pub(super) fn plural_dictionary(plural: &DialoguePlural) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("singular_source_text", plural.singular_source_text.as_str());
    dictionary.set("plural_source_text", plural.plural_source_text.as_str());
    dictionary.set("count", plural.count);
    dictionary.set("selected_arm", plural.selected_arm as i64);
    let mut resolution = VarDictionary::new();
    set_variant(
        &mut resolution,
        "attempts",
        plural
            .resolution
            .attempts
            .iter()
            .map(plural_attempt_dictionary)
            .collect::<VarArray>()
            .to_variant(),
    );
    // The dictionary keeps the flat shape: the selected arm repeats as either
    // the matched or the source-fallback arm.
    let (matched, matched_arm, source_fallback_arm, outcome) = match &plural.resolution.outcome {
        DialoguePluralResolutionOutcome::Translated { matched } => (
            matched.as_ref(),
            Some(plural.selected_arm),
            None,
            "translated",
        ),
        DialoguePluralResolutionOutcome::EnglishSourceFallback => (
            None,
            None,
            Some(plural.selected_arm),
            "english_source_fallback",
        ),
    };
    for (key, value) in [
        (
            "matched_locale",
            matched.map(|matched| matched.locale.as_str()),
        ),
        (
            "matched_context",
            matched.map(|matched| matched.context.as_str()),
        ),
        ("matched_key", matched.map(|matched| matched.key.as_str())),
    ] {
        set_variant(
            &mut resolution,
            key,
            value.map_or_else(Variant::nil, |value| value.to_variant()),
        );
    }
    for (key, arm) in [
        ("matched_arm", matched_arm),
        ("source_fallback_arm", source_fallback_arm),
    ] {
        set_variant(
            &mut resolution,
            key,
            arm.map_or_else(Variant::nil, |arm| (arm as i64).to_variant()),
        );
    }
    resolution.set("outcome", outcome);
    set_variant(&mut dictionary, "resolution", resolution.to_variant());
    dictionary
}

fn plural_attempt_dictionary(attempt: &PluralResolutionAttempt) -> Variant {
    let mut dictionary = VarDictionary::new();
    dictionary.set("locale", attempt.locale.as_str());
    dictionary.set("context", attempt.context.as_str());
    dictionary.set("key", attempt.key.as_str());
    set_variant(
        &mut dictionary,
        "selected_arm",
        attempt
            .selected_arm
            .map(|arm| (arm as i64).to_variant())
            .unwrap_or_else(Variant::nil),
    );
    dictionary.set("outcome", plural_outcome_name(&attempt.outcome));
    dictionary.to_variant()
}

fn plural_outcome_name(outcome: &PluralResolutionOutcome) -> &'static str {
    match outcome {
        PluralResolutionOutcome::MissingPluralForms => "missing_plural_forms",
        PluralResolutionOutcome::MissingEntry => "missing_entry",
        PluralResolutionOutcome::MissingTranslation => "missing_translation",
        PluralResolutionOutcome::Matched => "matched",
    }
}
