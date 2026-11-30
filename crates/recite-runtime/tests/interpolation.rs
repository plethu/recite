use std::cell::Cell;

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::{
    LocaleId, ScalarValue,
    compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId},
};
use recite_runtime::{
    DialogueEvent, DialogueSessionOptions, DialogueTrace, EmptyDialogueContext, LocaleResolution,
    localisation::{
        InterpolationValueProvider, InterpolationValues, LocaleError, LocaleProvider,
        PluralResolution, PluralResolutionAttempt, PluralResolutionOutcome, TextDomain,
    },
    next_with, start_scene, start_scene_with_options,
};

fn asset() -> recite_core::compiled::CompiledDialogue {
    let source = concat!(
        ":: start default\n",
        "> bind=(name:string=$display) @ycxgk0k\n",
        "  Hello, {name}; {name}!\n",
        "-> END\n",
    );
    compile_inputs(
        [CompileInput::new("dialogue/interpolation.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.0.1")
                .unwrap_or_else(|error| panic!("valid compiler version: {error}")),
            CompiledAssetId::new("interpolation")
                .unwrap_or_else(|error| panic!("valid asset id: {error}")),
            SourceMapId::new("interpolation-map")
                .unwrap_or_else(|error| panic!("valid source map id: {error}")),
            SchemaFingerprint::NoSchema,
        ),
    )
    .unwrap_or_else(|error| panic!("interpolation source compiles: {error:?}"))
    .asset
    .unwrap_or_else(|| panic!("interpolation source produces an asset"))
    .dialogue
}

#[test]
fn values_are_supplied_outside_session_and_rendered_after_lookup() {
    let asset = asset();
    let mut session = start_scene(&asset, None).unwrap();
    let mut values = InterpolationValues::new();
    values.insert("display".to_owned(), ScalarValue::from("Ada"));
    let event = next_with(
        &asset,
        &mut session,
        &EmptyDialogueContext,
        LocaleResolution::new().with_values(&values),
    )
    .unwrap();
    let DialogueEvent::Line(line) = event else {
        panic!("expected line");
    };
    assert_eq!(line.source_text, "Hello, {name}; {name}!");
    assert_eq!(line.text, "Hello, Ada; Ada!");
}

struct CountingValues {
    count: Cell<usize>,
}

fn plural_asset() -> recite_core::compiled::CompiledDialogue {
    let source = concat!(
        ":: start default\n",
        "> bind=(count:int=$remaining) @ycxgk0k\n",
        "  You have one letter.\n",
        "  | You have {count} letters.\n",
        "-> END\n",
    );
    compile_inputs(
        [CompileInput::new("dialogue/plural.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.0.1")
                .unwrap_or_else(|error| panic!("valid compiler version: {error}")),
            CompiledAssetId::new("plural")
                .unwrap_or_else(|error| panic!("valid asset id: {error}")),
            SourceMapId::new("plural-map")
                .unwrap_or_else(|error| panic!("valid source map id: {error}")),
            SchemaFingerprint::NoSchema,
        ),
    )
    .unwrap_or_else(|error| panic!("compile plural source: {error:?}"))
    .asset
    .unwrap_or_else(|| panic!("plural source emits an asset"))
    .dialogue
}

struct PluralProvider;

impl LocaleProvider for PluralProvider {
    fn lookup(
        &self,
        _id: &str,
        _source_text: &str,
        _domain: TextDomain,
        _locale: &recite_core::LocaleId,
        _variant: Option<&str>,
    ) -> Result<Option<String>, LocaleError> {
        Ok(None)
    }

    fn resolve_plural(
        &self,
        _id: &str,
        _source_singular: &str,
        _source_plural: &str,
        count: i64,
        _domain: TextDomain,
        _locale: &recite_core::LocaleId,
        _variant: Option<&str>,
    ) -> Result<PluralResolution, LocaleError> {
        Ok(PluralResolution {
            template: Some(if count == 1 {
                "Vous avez une lettre.".to_owned()
            } else {
                "Vous avez plusieurs lettres.".to_owned()
            }),
            selected_arm: Some(usize::from(count != 1)),
            matched_locale: Some(
                LocaleId::new("fr-FR").unwrap_or_else(|error| panic!("locale: {error}")),
            ),
            matched_context: Some("ycxgk0k".to_owned()),
            matched_key: Some("ycxgk0k".to_owned()),
            attempts: Vec::new(),
        })
    }
}

#[test]
fn plural_source_fallback_selects_english_forms_and_retains_selected_source() {
    let asset = plural_asset();
    let mut session = start_scene(&asset, None).unwrap();
    let mut values = InterpolationValues::new();
    values.insert("remaining".to_owned(), ScalarValue::from(2_i64));
    let DialogueEvent::Line(line) = next_with(
        &asset,
        &mut session,
        &recite_runtime::EmptyDialogueContext,
        LocaleResolution::new().with_values(&values),
    )
    .unwrap() else {
        panic!("expected plural line");
    };
    assert_eq!(line.source_text, "You have {count} letters.");
    assert_eq!(line.text, "You have 2 letters.");
    let plural = line.plural.expect("plural metadata");
    assert_eq!(plural.selected_arm, 1);
    assert_eq!(plural.resolution.source_fallback_arm, Some(1));
    assert_eq!(
        plural.resolution.outcome,
        recite_runtime::DialoguePluralResolutionOutcome::EnglishSourceFallback
    );
}

struct LocaleRuleWithoutTranslation;

impl LocaleProvider for LocaleRuleWithoutTranslation {
    fn lookup(
        &self,
        _id: &str,
        _source_text: &str,
        _domain: TextDomain,
        _locale: &recite_core::LocaleId,
        _variant: Option<&str>,
    ) -> Result<Option<String>, LocaleError> {
        Ok(None)
    }

    fn resolve_plural(
        &self,
        _id: &str,
        _source_singular: &str,
        _source_plural: &str,
        _count: i64,
        _domain: TextDomain,
        _locale: &recite_core::LocaleId,
        _variant: Option<&str>,
    ) -> Result<PluralResolution, LocaleError> {
        // This represents a locale rule `(n > 1)`, which selects arm 0 for
        // count 0. It must not control English source fallback without a
        // matching translated entry.
        Ok(PluralResolution {
            template: None,
            selected_arm: None,
            matched_locale: None,
            matched_context: None,
            attempts: vec![PluralResolutionAttempt {
                locale: LocaleId::new("fr").unwrap_or_else(|error| panic!("locale: {error}")),
                context: "ycxgk0k".to_owned(),
                key: "ycxgk0k".to_owned(),
                selected_arm: Some(0),
                outcome: PluralResolutionOutcome::MissingEntry,
            }],
            matched_key: None,
        })
    }
}

#[test]
fn source_fallback_ignores_unmatched_locale_plural_arm() {
    let asset = plural_asset();
    let mut session = start_scene_with_options(
        &asset,
        None,
        DialogueSessionOptions::new().with_locale(recite_core::LocaleId::new("fr").unwrap()),
    )
    .unwrap();
    let mut values = InterpolationValues::new();
    values.insert("remaining".to_owned(), ScalarValue::from(0_i64));
    let DialogueEvent::Line(line) = next_with(
        &asset,
        &mut session,
        &recite_runtime::EmptyDialogueContext,
        LocaleResolution::new()
            .with_provider(&LocaleRuleWithoutTranslation)
            .with_values(&values),
    )
    .unwrap() else {
        panic!("expected plural line");
    };
    assert_eq!(line.source_text, "You have {count} letters.");
    assert_eq!(line.text, "You have 0 letters.");
    assert_eq!(line.plural.expect("plural metadata").selected_arm, 1);
}

struct CountingPluralProvider {
    calls: Cell<usize>,
}

impl LocaleProvider for CountingPluralProvider {
    fn lookup(
        &self,
        _id: &str,
        _source_text: &str,
        _domain: TextDomain,
        _locale: &recite_core::LocaleId,
        _variant: Option<&str>,
    ) -> Result<Option<String>, LocaleError> {
        Ok(None)
    }

    fn resolve_plural(
        &self,
        _id: &str,
        _source_singular: &str,
        _source_plural: &str,
        _count: i64,
        _domain: TextDomain,
        _locale: &recite_core::LocaleId,
        _variant: Option<&str>,
    ) -> Result<PluralResolution, LocaleError> {
        self.calls.set(self.calls.get() + 1);
        Ok(PluralResolution {
            template: Some("Vous avez une lettre.".to_owned()),
            selected_arm: Some(0),
            matched_locale: Some(
                LocaleId::new("fr").unwrap_or_else(|error| panic!("locale: {error}")),
            ),
            matched_context: Some("ycxgk0k".to_owned()),
            matched_key: Some("ycxgk0k".to_owned()),
            attempts: Vec::new(),
        })
    }
}

#[test]
fn plural_translation_uses_one_structured_provider_resolution_call() {
    let asset = plural_asset();
    let mut session = start_scene_with_options(
        &asset,
        None,
        DialogueSessionOptions::new().with_locale(recite_core::LocaleId::new("fr").unwrap()),
    )
    .unwrap();
    let mut values = InterpolationValues::new();
    values.insert("remaining".to_owned(), ScalarValue::from(1_i64));
    let provider = CountingPluralProvider {
        calls: Cell::new(0),
    };
    let DialogueEvent::Line(line) = next_with(
        &asset,
        &mut session,
        &recite_runtime::EmptyDialogueContext,
        LocaleResolution::new()
            .with_provider(&provider)
            .with_values(&values),
    )
    .unwrap() else {
        panic!("expected plural line");
    };
    assert_eq!(provider.calls.get(), 1);
    assert_eq!(line.text, "Vous avez une lettre.");
}

#[test]
fn plural_provider_receives_count_and_translates_selected_form() {
    let asset = plural_asset();
    let mut session = start_scene_with_options(
        &asset,
        None,
        DialogueSessionOptions::new().with_locale(recite_core::LocaleId::new("fr-FR").unwrap()),
    )
    .unwrap();
    let mut values = InterpolationValues::new();
    values.insert("remaining".to_owned(), ScalarValue::from(1_i64));
    let trace = DialogueTrace::new();
    let DialogueEvent::Line(line) = next_with(
        &asset,
        &mut session,
        &recite_runtime::EmptyDialogueContext,
        LocaleResolution::new()
            .with_provider(&PluralProvider)
            .with_values(&values)
            .with_trace(&trace),
    )
    .unwrap() else {
        panic!("expected plural line");
    };
    assert_eq!(line.source_text, "You have one letter.");
    assert_eq!(line.text, "Vous avez une lettre.");
}

#[test]
fn plural_count_rejects_missing_wrong_type_and_negative_values() {
    let asset = plural_asset();
    for value in [ScalarValue::from("two"), ScalarValue::from(-1_i64)] {
        let mut session = start_scene(&asset, None).unwrap();
        let mut values = InterpolationValues::new();
        values.insert("remaining".to_owned(), value);
        let error = next_with(
            &asset,
            &mut session,
            &recite_runtime::EmptyDialogueContext,
            LocaleResolution::new().with_values(&values),
        )
        .expect_err("invalid count is rejected");
        assert!(matches!(
            error,
            recite_runtime::DialogueError::InvalidPluralCount { .. }
        ));
    }
}

impl InterpolationValueProvider for CountingValues {
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        self.count.set(self.count.get() + 1);
        Ok((name == "display").then(|| ScalarValue::from("Ada")))
    }
}

#[test]
fn repeated_placeholder_resolves_its_provider_value_once() {
    let asset = asset();
    let mut session = start_scene(&asset, None).unwrap();
    let values = CountingValues {
        count: Cell::new(0),
    };
    let event = next_with(
        &asset,
        &mut session,
        &EmptyDialogueContext,
        LocaleResolution::new().with_values(&values),
    )
    .unwrap();
    let DialogueEvent::Line(line) = event else {
        panic!("expected line");
    };
    assert_eq!(line.text, "Hello, Ada; Ada!");
    assert_eq!(values.count.get(), 1);
}
