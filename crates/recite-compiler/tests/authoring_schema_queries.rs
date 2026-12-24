#![cfg(test)]

use std::collections::BTreeSet;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CompletionCandidateKind, QueryResult, SavedDocument,
    SnapshotGeneration,
};
use recite_core::{
    DocumentKey, SourcePosition,
    schema::{
        ContextualMetadataDomain, MetadataContextSelector, MetadataDefinition,
        MetadataDomainDefinition, MetadataTarget, MissingMetadataContextPolicy, ProjectSchema,
        ProjectionQueryFunctionDefinition, SchemaPresentationProjectorDefinition,
        SchemaProjectionSelector, SchemaTypeRef,
    },
};

fn key(value: &str) -> DocumentKey {
    DocumentKey::new(value).expect("valid document key")
}

fn position(line: u32, column: u32) -> SourcePosition {
    SourcePosition::new(line, column).expect("valid source position")
}

/// Hindi writes some consonants together with a sign that isn't a letter or a digit.
#[test]
fn completing_a_half_typed_name_replaces_all_of_it() {
    let schema = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        r#"{"schema_version": 1, "conditions": {"हिन्दी_है": {}}}"#,
    )
    .schema
    .expect("valid schema");
    let mut kernel = AuthoringKernel::with_schema(schema).expect("valid schema");
    let typed = "हिन्द";
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(
                key("main.recite"),
                format!(":: start default\n:if {typed}\n  -> END\n-> END\n"),
            )],
            [],
        ))
        .expect("source accepted");
    let end = 5 + u32::try_from(typed.chars().count()).expect("a short name");
    let QueryResult::Ready(candidates) = kernel
        .snapshot()
        .complete(&key("main.recite"), position(2, end))
    else {
        panic!("completion is ready");
    };
    let candidate = candidates
        .iter()
        .find(|candidate| candidate.name() == "हिन्दी_है")
        .expect("the condition is offered");
    assert_eq!(candidate.replace_span().start, position(2, 5));
}

#[test]
fn projection_enumeration_is_explicit_and_typed() {
    let mut schema = ProjectSchema::empty_v1();
    schema.projection_queries.insert(
        "is_ready".to_owned(),
        ProjectionQueryFunctionDefinition::new(SchemaTypeRef::Bool),
    );
    schema.presentation_projectors.insert(
        "hud".to_owned(),
        SchemaPresentationProjectorDefinition::new(SchemaProjectionSelector::RuntimeEvent {
            kind: "dialogue".to_owned(),
        }),
    );
    let kernel = AuthoringKernel::with_schema(schema).expect("valid schema");
    let QueryResult::Ready(candidates) = kernel.snapshot().projection_candidates("hud") else {
        panic!("known projector is available");
    };
    assert!(candidates.iter().any(|candidate| {
        candidate.name() == "hud"
            && candidate.kind() == CompletionCandidateKind::ProjectionProjector
    }));
    assert!(matches!(
        kernel.snapshot().projection_candidates("missing"),
        QueryResult::NoMatch
    ));
}

#[test]
fn contextual_metadata_uses_canonical_inherited_and_key_context() {
    let mut schema = ProjectSchema::empty_v1();
    for (name, domain) in [("tone", "tone_by_subject"), ("voice", "voice_by_speaker")] {
        schema.metadata.insert(name.to_owned(), {
            let mut metadata = MetadataDefinition::new(
                BTreeSet::from([MetadataTarget::Line]),
                SchemaTypeRef::Symbol,
            );
            metadata.domain = Some(domain.to_owned());
            metadata
        });
    }
    schema.metadata_domains.insert(
        "tone_by_subject".to_owned(),
        MetadataDomainDefinition::Contextual({
            let mut domain = ContextualMetadataDomain::new(MetadataContextSelector::MetadataKey(
                "subject".to_owned(),
            ));
            domain.values_by_context =
                BTreeSet::from([("warm".to_owned(), BTreeSet::from(["market".to_owned()]))])
                    .into_iter()
                    .collect();
            domain
        }),
    );
    schema.metadata_domains.insert(
        "voice_by_speaker".to_owned(),
        MetadataDomainDefinition::Contextual({
            let mut domain = ContextualMetadataDomain::new(MetadataContextSelector::FieldSpeaker);
            domain.values_by_context =
                BTreeSet::from([("hazel".to_owned(), BTreeSet::from(["soft".to_owned()]))])
                    .into_iter()
                    .collect();
            domain
        }),
    );
    for ending in ["\n", "\r\n", "\r"] {
        let mut kernel = AuthoringKernel::with_schema(schema.clone()).expect("valid schema");
        kernel
            .apply(AuthoringRequest::new(
                SnapshotGeneration::initial(),
                [SavedDocument::new(
                    key("main.recite"),
                    ":: start speaker=hazel\n> line subject=warm tone=\n> line voice=\n"
                        .replace('\n', ending),
                )],
                [],
            ))
            .expect("context fixture accepted");
        let document = key("main.recite");
        let QueryResult::Ready(tone) = kernel.snapshot().complete(&document, position(2, 26))
        else {
            panic!("metadata-key context resolves");
        };
        assert_eq!(
            tone.iter()
                .map(|candidate| candidate.name())
                .collect::<Vec<_>>(),
            ["market"]
        );
        let QueryResult::Ready(voice) = kernel.snapshot().complete(&document, position(3, 14))
        else {
            panic!("block default speaker context resolves");
        };
        assert_eq!(
            voice
                .iter()
                .map(|candidate| candidate.name())
                .collect::<Vec<_>>(),
            ["soft"]
        );
    }
}

#[test]
fn contextual_metadata_rejects_duplicate_and_wrong_target_context() {
    let mut schema = ProjectSchema::empty_v1();
    schema.metadata.insert("tone".to_owned(), {
        let mut metadata = MetadataDefinition::new(
            BTreeSet::from([MetadataTarget::Line]),
            SchemaTypeRef::Symbol,
        );
        metadata.domain = Some("tone_by_subject".to_owned());
        metadata
    });
    schema.metadata_domains.insert(
        "tone_by_subject".to_owned(),
        MetadataDomainDefinition::Contextual({
            let mut domain = ContextualMetadataDomain::new(MetadataContextSelector::MetadataKey(
                "subject".to_owned(),
            ));
            domain.values_by_context =
                BTreeSet::from([("warm".to_owned(), BTreeSet::from(["market".to_owned()]))])
                    .into_iter()
                    .collect();
            domain.missing_context = MissingMetadataContextPolicy::Empty;
            domain
        }),
    );
    let mut kernel = AuthoringKernel::with_schema(schema).expect("valid schema");
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(
                key("main.recite"),
                ":: start\n> line subject=warm subject=warm tone=\n",
            )],
            [],
        ))
        .expect("context fixture accepted");
    let result = kernel
        .snapshot()
        .complete(&key("main.recite"), position(2, 48));
    assert!(matches!(
        result,
        QueryResult::Partial { .. } | QueryResult::Unavailable { .. }
    ));
}
