use std::collections::{BTreeMap, BTreeSet};

use recite_core::schema::{
    ContextualMetadataDomain, EnumTypeDefinition, FlatMetadataDomain, MetadataContextSelector,
    MetadataDefinition, MetadataDomainDefinition, MetadataTarget, MissingMetadataContextPolicy,
    ProjectSchema, RegistryDefinition, SchemaTypeDefinition, SchemaTypeRef, SpeakerDefinition,
};

pub(super) fn metadata_schema() -> ProjectSchema {
    let mut schema = ProjectSchema::empty_v1();
    schema.types = BTreeMap::from([(
        "mood_kind".to_owned(),
        SchemaTypeDefinition::Enum(EnumTypeDefinition::new(symbols(&["alert", "calm"]))),
    )]);
    schema.registries = BTreeMap::from([(
        "sound".to_owned(),
        RegistryDefinition::new(symbols(&["door_close", "snap"])),
    )]);
    schema.speakers = BTreeMap::from([
        ("hazel".to_owned(), SpeakerDefinition::default()),
        ("rhea".to_owned(), SpeakerDefinition::default()),
    ]);
    let mut sfx = MetadataDefinition::new(
        BTreeSet::from([MetadataTarget::Choice, MetadataTarget::Line]),
        SchemaTypeRef::Registry("sound".to_owned()),
    );
    sfx.repeatable = true;
    schema.metadata = BTreeMap::from([
        (
            "block_tag".to_owned(),
            block_metadata(SchemaTypeRef::Symbol),
        ),
        ("caption".to_owned(), line_metadata(SchemaTypeRef::String)),
        ("flag".to_owned(), line_metadata(SchemaTypeRef::Bool)),
        (
            "mood".to_owned(),
            line_metadata(SchemaTypeRef::Enum("mood_kind".to_owned())),
        ),
        ("portrait".to_owned(), line_metadata(SchemaTypeRef::String)),
        ("priority".to_owned(), line_metadata(SchemaTypeRef::Int)),
        ("sfx".to_owned(), sfx),
        ("route".to_owned(), line_metadata(SchemaTypeRef::Symbol)),
        ("talker".to_owned(), line_metadata(SchemaTypeRef::Speaker)),
        ("weight".to_owned(), line_metadata(SchemaTypeRef::Float)),
    ]);
    schema
}

pub(super) fn metadata_domain_schema() -> ProjectSchema {
    let mut schema = metadata_schema();
    let mut portrait_all = FlatMetadataDomain::default();
    portrait_all.values = symbols(&["flat", "neutral"]);
    let mut portrait_by_speaker = contextual(
        MetadataContextSelector::FieldSpeaker,
        &[
            ("hazel", &["flat", "hazel", "neutral"]),
            ("rhea", &["flat"]),
        ],
    );
    portrait_by_speaker.missing_context = MissingMetadataContextPolicy::Fallback {
        domain: "portrait_all".to_owned(),
    };
    schema.metadata_domains = BTreeMap::from([
        (
            "portrait_all".to_owned(),
            MetadataDomainDefinition::Flat(portrait_all),
        ),
        (
            "portrait_by_speaker".to_owned(),
            MetadataDomainDefinition::Contextual(portrait_by_speaker),
        ),
        (
            "emotion_by_subject".to_owned(),
            MetadataDomainDefinition::Contextual(contextual(
                MetadataContextSelector::MetadataKey("subject".to_owned()),
                &[("hazel", &["guarded", "wry"]), ("rhea", &["angry", "calm"])],
            )),
        ),
        (
            "portrait_by_speaker_diagnostic".to_owned(),
            MetadataDomainDefinition::Contextual(contextual(
                MetadataContextSelector::FieldSpeaker,
                &[("hazel", &["flat"])],
            )),
        ),
    ]);
    let mut subject = line_metadata(SchemaTypeRef::Symbol);
    subject.repeatable = true;
    let mut block_context = block_metadata(SchemaTypeRef::Symbol);
    block_context.domain = Some("portrait_by_speaker_diagnostic".to_owned());
    schema.metadata.extend([
        (
            "portrait_domain".to_owned(),
            line_symbol_in("portrait_by_speaker"),
        ),
        ("emotion".to_owned(), line_symbol_in("emotion_by_subject")),
        ("subject".to_owned(), subject),
        ("block_context".to_owned(), block_context),
        ("tags".to_owned(), line_symbol_in("portrait_all")),
    ]);
    schema
}

fn line_metadata(type_ref: SchemaTypeRef) -> MetadataDefinition {
    MetadataDefinition::new(BTreeSet::from([MetadataTarget::Line]), type_ref)
}

fn block_metadata(type_ref: SchemaTypeRef) -> MetadataDefinition {
    MetadataDefinition::new(BTreeSet::from([MetadataTarget::Block]), type_ref)
}

fn line_symbol_in(domain: &str) -> MetadataDefinition {
    let mut metadata = line_metadata(SchemaTypeRef::Symbol);
    metadata.domain = Some(domain.to_owned());
    metadata
}

fn contextual(
    selector: MetadataContextSelector,
    values_by_context: &[(&str, &[&str])],
) -> ContextualMetadataDomain {
    let mut domain = ContextualMetadataDomain::new(selector);
    domain.values_by_context = values_by_context
        .iter()
        .map(|(context, values)| ((*context).to_owned(), symbols(values)))
        .collect();
    domain
}

fn symbols(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}
