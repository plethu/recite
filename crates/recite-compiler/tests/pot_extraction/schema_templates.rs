use std::collections::BTreeMap;

use recite_compiler::pot::extract_pot_with_schema;
use recite_core::{
    AvailabilityReasonId,
    schema::{
        AvailabilityReasonDefinition, ConditionDefinition, ConditionReturnType, EnumTypeDefinition,
        ParameterDefinition, PresentationAffordanceOutputDefinition,
        PresentationLabelArgDefinition, PresentationLabelDefinition, ProducerOrigin, ProjectSchema,
        ProjectionInput, ProjectionInputRef, ProjectionOutputTarget, ProjectionQueryDefinition,
        ProjectionQueryFunctionDefinition, SchemaLiteralValue,
        SchemaPresentationProjectorDefinition, SchemaProjectionInputSource,
        SchemaProjectionSelector, SchemaTypeDefinition, SchemaTypeRef, SpeakerDefinition,
    },
};

use super::{fixture_support, project_inputs};

#[test]
fn extracts_lines_choices_and_speaker_display_names_to_pot() {
    let mut schema = ProjectSchema::empty_v1();
    schema.speakers = BTreeMap::from([
        ("narrator".to_owned(), SpeakerDefinition::named("Narrator")),
        ("hazel".to_owned(), SpeakerDefinition::named("Hazel")),
        ("silent".to_owned(), SpeakerDefinition::default()),
    ]);
    add_project_input_conditions(&mut schema);

    let report = extract_pot_with_schema(project_inputs(), &schema);
    assert!(report.is_ok(), "{:?}", report.diagnostics);
    let pot = report.catalog.expect("valid inputs produce a POT catalog");

    fixture_support::assert_text_snapshot(
        &pot.to_pot_string(),
        "pot_extraction__lines_choices_and_speaker_display_names".to_owned(),
    );
}

#[test]
fn extracts_availability_reason_templates_to_pot_in_schema_order() {
    let mut schema = ProjectSchema::empty_v1();
    schema.availability_reasons = BTreeMap::from([
        (
            AvailabilityReasonId::new("z_reason").expect("valid reason id"),
            AvailabilityReasonDefinition::new("Zed is blocked."),
        ),
        (
            AvailabilityReasonId::new("trust_too_low").expect("valid reason id"),
            {
                let mut reason =
                    AvailabilityReasonDefinition::new("{subject} does not trust {target} enough.");
                reason.params = vec![
                    ParameterDefinition::new("subject", SchemaTypeRef::Speaker),
                    ParameterDefinition::new("target", SchemaTypeRef::Speaker),
                ];
                reason.origin = Some(ProducerOrigin::new("script_member", "schema/reasons.rs"));
                reason
            },
        ),
    ]);
    add_project_input_conditions(&mut schema);

    let report = extract_pot_with_schema(project_inputs(), &schema);
    assert!(report.is_ok(), "{:?}", report.diagnostics);
    let pot = report.catalog.expect("valid inputs produce a POT catalog");
    let reason_entries = pot
        .entries
        .iter()
        .filter(|entry| entry.context.starts_with("availability_reason:"))
        .collect::<Vec<_>>();

    assert_eq!(
        reason_entries
            .iter()
            .map(|entry| entry.context.as_str())
            .collect::<Vec<_>>(),
        [
            "availability_reason:trust_too_low",
            "availability_reason:z_reason"
        ]
    );
    assert_eq!(
        reason_entries[0].source_text,
        "{subject} does not trust {target} enough."
    );
    assert_eq!(reason_entries[0].comments, ["availability reason template"]);
}

#[test]
fn extracts_presentation_label_templates_to_pot() {
    let mut schema = ProjectSchema::empty_v1();
    schema.projection_queries.insert("actor_skill".to_owned(), {
        let mut function = ProjectionQueryFunctionDefinition::new(SchemaTypeRef::Int);
        function.params = vec![ParameterDefinition::new("skill", SchemaTypeRef::String)];
        function.max_calls_per_event = Some(1);
        function
    });
    schema.presentation_projectors = BTreeMap::from([("choice_skill_prefix".to_owned(), {
        let mut projector =
            SchemaPresentationProjectorDefinition::new(SchemaProjectionSelector::RuntimeEvent {
                kind: "prompt".to_owned(),
            });
        projector.inputs = vec![
            {
                let mut input = ProjectionInput::new(
                    "skill",
                    SchemaProjectionInputSource::Literal(SchemaLiteralValue::String(
                        "Speech".to_owned(),
                    )),
                    SchemaTypeRef::String,
                );
                input.required = true;
                input
            },
            {
                let mut input = ProjectionInput::new(
                    "threshold",
                    SchemaProjectionInputSource::Literal(SchemaLiteralValue::Int(20)),
                    SchemaTypeRef::Int,
                );
                input.required = true;
                input
            },
        ];
        projector.queries = BTreeMap::from([("current".to_owned(), {
            let mut query = ProjectionQueryDefinition::new("actor_skill");
            query.args = vec![ProjectionInputRef::Input {
                name: "skill".to_owned(),
            }];
            query
        })]);
        projector.outputs = BTreeMap::from([("prefix".to_owned(), {
            let mut output = PresentationAffordanceOutputDefinition::new(
                ProjectionOutputTarget::Candidate,
                "badge",
                "prefix",
            );
            output.label = Some({
                let mut label = PresentationLabelDefinition::new(
                    "skill_check_prefix",
                    "[{skill} {current}/{threshold}]",
                );
                label.args = BTreeMap::from([
                    (
                        "skill".to_owned(),
                        PresentationLabelArgDefinition::new(
                            ProjectionInputRef::Input {
                                name: "skill".to_owned(),
                            },
                            SchemaTypeRef::String,
                        ),
                    ),
                    (
                        "current".to_owned(),
                        PresentationLabelArgDefinition::new(
                            ProjectionInputRef::QueryResult {
                                name: "current".to_owned(),
                            },
                            SchemaTypeRef::Int,
                        ),
                    ),
                    (
                        "threshold".to_owned(),
                        PresentationLabelArgDefinition::new(
                            ProjectionInputRef::Input {
                                name: "threshold".to_owned(),
                            },
                            SchemaTypeRef::Int,
                        ),
                    ),
                ]);
                label
            });
            output
        })]);
        projector
    })]);
    add_project_input_conditions(&mut schema);

    let report = extract_pot_with_schema(project_inputs(), &schema);
    assert!(report.is_ok(), "{:?}", report.diagnostics);
    let pot = report.catalog.expect("valid inputs produce a POT catalog");
    let label_entries = pot
        .entries
        .iter()
        .filter(|entry| entry.context.starts_with("presentation_label:"))
        .collect::<Vec<_>>();

    assert_eq!(label_entries.len(), 1);
    assert_eq!(
        label_entries[0].context,
        "presentation_label:skill_check_prefix"
    );
    assert_eq!(
        label_entries[0].source_text,
        "[{skill} {current}/{threshold}]"
    );
    assert_eq!(
        label_entries[0].comments,
        ["presentation label template: prefix"]
    );
}

fn add_project_input_conditions(schema: &mut ProjectSchema) {
    for speaker in ["narrator", "hazel"] {
        schema.speakers.entry(speaker.to_owned()).or_default();
    }
    for (name, value) in [("actor_kind", "player"), ("thread_kind", "thread")] {
        schema.types.insert(
            name.to_owned(),
            SchemaTypeDefinition::Enum(EnumTypeDefinition::new([value.to_owned()].into())),
        );
    }
    schema.types.insert(
        "stage_kind".to_owned(),
        SchemaTypeDefinition::Enum(EnumTypeDefinition::new(
            ["ready".to_owned(), "waiting".to_owned()].into(),
        )),
    );
    schema.conditions.insert("trusts".to_owned(), {
        let mut condition = ConditionDefinition::default();
        condition.params = vec![ParameterDefinition::new(
            "actor",
            SchemaTypeRef::Enum("actor_kind".to_owned()),
        )];
        condition
    });
    schema.conditions.insert("stage".to_owned(), {
        let mut condition = ConditionDefinition::default();
        condition.params = vec![ParameterDefinition::new(
            "thread",
            SchemaTypeRef::Enum("thread_kind".to_owned()),
        )];
        condition.returns = ConditionReturnType::Enum("stage_kind".to_owned());
        condition
    });
}
