use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest, compile_inputs};
use recite_core::{
    ScalarValue, Value,
    compiled::{
        CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    },
    schema::load_schema_source_str,
};
use recite_runtime::{
    ChoiceAvailabilityReasonTree, ChoiceEchoMode, ConditionEvaluationError, ConditionQuery,
    ConditionValue, DialogueEvent, DialogueSession, LocaleResolution,
    localisation::InterpolationValues, next_with, start_scene,
};

const OPERATIONS: usize = 64;
const SOURCE: &str = include_str!("../../../../fixtures/recite/valid/language_pressure.recite");
const PLURAL_SOURCE: &str = concat!(
    ":: start default\n",
    "> bind=(count:int=$letters) bind=(name:string=$traveller_name) @pl7n3qx\n",
    "  {name} has one letter waiting.\n",
    "  | {name} has {count} letters waiting.\n",
    "  ? requires=(holds(\"lantern\")) @lk4m2vd\n",
    "    Light the way.\n",
    "    -> END\n",
    "  ? @lv9r6tc\n",
    "    Leave.\n",
    "    -> END\n",
);
const PLURAL_SCHEMA: &str = r#"
schema_version = 1

[producer]
id = "plural-bound-text"

[conditions.holds]
params = [{ name = "item", type = "string" }]
returns = "bool"

[conditions.holds.availability_reason]
reason = "needs_item"

[conditions.holds.availability_reason.args.item]
kind = "binding"
name = "item"

[availability_reasons.needs_item]
template = "You need the {item} first."
params = [{ name = "item", type = "string" }]
"#;

/// Every condition fails, so a gated choice renders its availability reason.
pub(super) fn locked(
    _query: ConditionQuery<'_>,
) -> Result<ConditionValue, ConditionEvaluationError> {
    Ok(ConditionValue::Bool(false))
}

pub(super) struct BoundText {
    pub(super) asset: CompiledDialogue,
    pub(super) sessions: Vec<DialogueSession>,
    pub(super) values: InterpolationValues,
    pub(super) events: Vec<DialogueEvent>,
    expected_event: DialogueEvent,
    expected_session: DialogueSession,
}

pub(super) fn authored() -> BoundText {
    let mut values = InterpolationValues::new();
    values.insert("traveller_name".to_owned(), ScalarValue::from("Élise 🦊"));
    values.insert("topic".to_owned(), ScalarValue::from("la marée"));
    prepare(authored_asset(), values, validate_prompt)
}

/// A plural line, rendered through the selected form, with a choice its condition blocks.
pub(super) fn plural() -> BoundText {
    let mut values = InterpolationValues::new();
    values.insert("traveller_name".to_owned(), ScalarValue::from("Élise 🦊"));
    values.insert("letters".to_owned(), ScalarValue::from(3_i64));
    prepare(plural_asset(), values, validate_plural_prompt)
}

fn prepare(
    asset: CompiledDialogue,
    values: InterpolationValues,
    validate_event: fn(&DialogueEvent),
) -> BoundText {
    let session = start_scene(&asset, None)
        .unwrap_or_else(|error| panic!("bound-text fixture starts: {error}"));
    let mut expected_session = session.clone();
    let expected_event = next_with(
        &asset,
        &mut expected_session,
        &locked,
        LocaleResolution::new().with_values(&values),
    )
    .unwrap_or_else(|error| panic!("bound-text fixture emits a prompt: {error}"));
    validate_event(&expected_event);
    BoundText {
        asset,
        sessions: vec![session; OPERATIONS],
        values,
        events: Vec::with_capacity(OPERATIONS),
        expected_event,
        expected_session,
    }
}

fn authored_asset() -> CompiledDialogue {
    let report = compile_inputs(
        [CompileInput::new(
            "fixtures/recite/valid/language_pressure.recite",
            SOURCE,
        )],
        CompileOptions::new(
            CompilerVersion::new("0.0.1")
                .unwrap_or_else(|error| panic!("valid compiler version: {error}")),
            CompiledAssetId::new("bound-text")
                .unwrap_or_else(|error| panic!("valid asset ID: {error}")),
            SourceMapId::new("bound-text-map")
                .unwrap_or_else(|error| panic!("valid source map ID: {error}")),
            SchemaFingerprint::NoSchema,
        ),
    )
    .unwrap_or_else(|error| panic!("bound-text fixture compiles: {error}"));
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report
        .asset
        .unwrap_or_else(|| panic!("bound-text fixture emits an asset"))
        .dialogue
}

fn plural_asset() -> CompiledDialogue {
    let source = load_schema_source_str("schema.toml", PLURAL_SCHEMA);
    assert!(source.diagnostics.is_empty(), "{:?}", source.diagnostics);
    let source = source
        .source
        .unwrap_or_else(|| panic!("plural bound-text schema loads"));
    let schema = source.schema();
    let report = CompileRequest::new(
        [CompileInput::new("dialogue/plural.recite", PLURAL_SOURCE)],
        CompileOptions::new(
            CompilerVersion::new("0.0.1")
                .unwrap_or_else(|error| panic!("valid compiler version: {error}")),
            CompiledAssetId::new("plural-bound-text")
                .unwrap_or_else(|error| panic!("valid asset ID: {error}")),
            SourceMapId::new("plural-bound-text-map")
                .unwrap_or_else(|error| panic!("valid source map ID: {error}")),
            schema.canonical_fingerprint(),
        ),
        Some(schema),
    )
    .asset()
    .unwrap_or_else(|error| panic!("plural bound-text fixture compiles: {error:?}"));
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report
        .asset
        .unwrap_or_else(|| panic!("plural bound-text fixture emits an asset"))
        .dialogue
}

fn validate_plural_prompt(event: &DialogueEvent) {
    let DialogueEvent::Prompt { line, choices } = event else {
        panic!("plural bound-text fixture must emit a prompt");
    };
    let line = line
        .as_ref()
        .unwrap_or_else(|| panic!("plural bound-text prompt retains its line"));
    assert_eq!(line.text, "Élise 🦊 has 3 letters waiting.");
    assert!(line.plural.is_some());
    assert_eq!(choices.len(), 2);
    let Some(ChoiceAvailabilityReasonTree::Reason(reason)) = choices[0].availability.reason_tree()
    else {
        panic!("the gated choice carries its reason");
    };
    assert_eq!(reason.text, "You need the lantern first.");
    assert!(choices[1].availability.is_available());
}

fn validate_prompt(event: &DialogueEvent) {
    let DialogueEvent::Prompt { line, choices } = event else {
        panic!("bound-text fixture must emit a prompt");
    };
    let line = line
        .as_ref()
        .unwrap_or_else(|| panic!("bound-text prompt retains its line"));
    assert_eq!(line.id.as_str(), "bt20t3f");
    assert_eq!(
        line.source_text,
        "[slow]The tide is turning, {traveller_name}.[/slow]"
    );
    assert_eq!(line.text, "[slow]The tide is turning, Élise 🦊.[/slow]");
    assert_eq!(line.speaker.as_ref().map(|id| id.as_str()), Some("élise"));
    assert!(line.plural.is_none());
    assert_eq!(line.metadata.len(), 2);
    for (entry, expected) in line.metadata.iter().zip(["calm", "urgent"]) {
        assert_eq!(entry.key, "mood");
        assert_eq!(entry.value, Value::Scalar(ScalarValue::from(expected)));
        assert!(entry.source_span.is_some());
        assert!(entry.key_span.is_none());
        assert!(entry.value_span.is_none());
    }
    assert_eq!(choices.len(), 1);
    let choice = &choices[0];
    assert_eq!(choice.id.as_str(), "ask_news");
    assert_eq!(choice.source_text, "Tell me about {topic}.");
    assert_eq!(choice.text, "Tell me about la marée.");
    assert_eq!(choice.echo, ChoiceEchoMode::None);
    assert!(choice.availability.is_available());
    assert!(choice.availability.primary_reason().is_none());
    assert!(choice.availability.reason_tree().is_none());
    assert_eq!(choice.metadata.len(), 1);
    assert_eq!(choice.metadata[0].key, "tone");
    assert_eq!(
        choice.metadata[0].value,
        Value::Scalar(ScalarValue::from("plain"))
    );
    assert!(choice.metadata[0].source_span.is_some());
    assert!(choice.metadata[0].key_span.is_none());
    assert!(choice.metadata[0].value_span.is_none());
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the benchmark harness hands each setup value to its teardown by value"
)]
pub(super) fn validate(workload: BoundText) {
    assert_eq!(workload.sessions.len(), OPERATIONS);
    assert_eq!(workload.events.len(), OPERATIONS);
    for (session, event) in workload.sessions.iter().zip(&workload.events) {
        assert_eq!(event, &workload.expected_event);
        assert_eq!(session, &workload.expected_session);
    }
}
