use super::*;
use recite_core::schema::{ParameterDefinition, SchemaTypeRef};

#[test]
fn declaration_browser_preserves_all_families_and_sorts_names() -> Result<(), String> {
    let report = recite_core::schema::load_schema_manifest_str(
        "full_manifest.json",
        include_str!("../../../../../../../fixtures/schema/valid/full_manifest.json"),
    );
    let schema = report
        .schema
        .ok_or_else(|| format!("{:?}", report.diagnostics))?;
    let rows = entries(&schema);
    assert!(
        rows.windows(2)
            .all(|pair| (&pair[0].0, &pair[0].1) <= (&pair[1].0, &pair[1].1))
    );
    let item = || Detail::Parameters(vec![("item".into(), "item".into())]);
    for (name, kind, detail) in [
        ("can_open", "Condition", item()),
        ("open", "Effect request", item()),
        ("rhea", "Speaker", Detail::Text("rhea".into())),
        ("item", "Registry", Detail::Text("brass_key".into())),
    ] {
        assert!(
            rows.iter()
                .any(|row| row == &(name.into(), kind.into(), detail.clone())),
            "{name}: {rows:?}"
        );
    }
    for (kind, names) in [
        ("type", vec!["mood"]),
        ("availability_reason", vec!["missing_key"]),
        ("metadata_domain", vec!["tone", "tone_by_speaker"]),
        ("metadata", vec!["skill", "threshold", "tag"]),
        ("projection_query", vec!["actor_skill"]),
        ("presentation_projector", vec!["choice_skill_prefix"]),
        ("markup", vec!["slow"]),
    ] {
        for name in names {
            assert!(
                rows.iter()
                    .any(|row| row.0 == name && row.1 == kind_label(kind)),
                "missing {kind}:{name}"
            );
        }
    }
    assert_eq!(kind_label("unsupported"), "");
    Ok(())
}

#[test]
fn parameter_signatures_use_author_facing_types_and_nested_list_names() {
    let params = [
        ("text", SchemaTypeRef::String),
        ("symbol", SchemaTypeRef::Symbol),
        ("integer", SchemaTypeRef::Int),
        ("number", SchemaTypeRef::Float),
        ("flag", SchemaTypeRef::Bool),
        ("actor", SchemaTypeRef::Speaker),
        ("mood", SchemaTypeRef::Enum("mood".into())),
        (
            "items",
            SchemaTypeRef::Array(Box::new(SchemaTypeRef::Registry("item".into()))),
        ),
    ]
    .map(|(name, type_ref)| ParameterDefinition::new(name, type_ref));
    assert_eq!(
        signature(&params),
        [
            ("text", "Text"),
            ("symbol", "Symbol"),
            ("integer", "Integer"),
            ("number", "Number"),
            ("flag", "True or false"),
            ("actor", "Speaker"),
            ("mood", "mood"),
            ("items", "List of item"),
        ]
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
    );
    assert_eq!(signature(&[]), []);
    assert_eq!(kind_label("condition"), "Condition");
    assert_eq!(kind_label("effect"), "Effect request");
    assert_eq!(kind_label("speaker"), "Speaker");
    assert_eq!(kind_label("registry"), "Registry");
}

// The row already names the speaker by id, so a shared display name stays bare.
#[test]
fn a_speaker_s_detail_is_its_display_name_even_when_shared() -> Result<(), String> {
    let report = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        r#"{"schema_version":1,"speakers":{"guard_a":{"display_name":"Guard"},"guard_b":{"display_name":"Guard"},"warden":{}}}"#,
    );
    let schema = report
        .schema
        .ok_or_else(|| format!("{:?}", report.diagnostics))?;
    let details: Vec<_> = entries(&schema)
        .into_iter()
        .map(|(name, _, detail)| (name, detail))
        .collect();
    assert_eq!(
        details,
        [
            ("guard_a".into(), Detail::Text("Guard".into())),
            ("guard_b".into(), Detail::Text("Guard".into())),
            ("warden".into(), Detail::Text("warden".into())),
        ]
    );
    Ok(())
}

#[test]
fn inputs_are_listed_with_the_type_the_game_supplies() -> Result<(), String> {
    let report = recite_core::schema::load_schema_manifest_str(
        "inputs_manifest.json",
        include_str!("../../../../../../../fixtures/schema/valid/inputs_manifest.json"),
    );
    let schema = report
        .schema
        .ok_or_else(|| format!("{:?}", report.diagnostics))?;
    let input = |name: &str, kind: &str| {
        (
            name.to_owned(),
            "Input".to_owned(),
            Detail::Text(kind.into()),
        )
    };
    assert_eq!(
        entries(&schema),
        [
            input("has_met", "true or false"),
            input("letters_remaining", "whole number"),
            input("toll", "finite number"),
            input("traveller_name", "text"),
        ]
    );
    assert_eq!(kind_label("input"), "Input");
    Ok(())
}
