use std::collections::BTreeSet;

use recite_bevy::{
    ConditionValue, DialogueArgument, EffectMode, ReciteAnswer, ReciteArgumentError, ReciteCall,
    ReciteCondition, ReciteEffect, ReciteId, ReciteSchema, ReciteSymbols, SchemaTypeRef,
};
use recite_core::schema::{ConditionReturnType, SchemaTypeDefinition, load_schema_manifest_str};

#[derive(ReciteId, Debug, PartialEq)]
#[recite(name = "item")]
struct ItemId(String);

#[derive(ReciteSymbols, Debug, PartialEq)]
enum Mood {
    Calm,
    #[recite(name = "on_edge")]
    Tense,
}

#[derive(ReciteEffect, Debug, PartialEq)]
#[recite(immediate, blocking)]
struct GrantItem {
    item: ItemId,
    r#type: String,
    #[recite(name = "count")]
    amount: i64,
    mood: Mood,
}

#[derive(ReciteEffect, Debug, PartialEq)]
#[recite(name = "chime", deferred)]
struct PlayHTTPChime;

#[derive(ReciteCondition, Debug, PartialEq)]
struct HasItem {
    item: ItemId,
}

#[derive(ReciteCondition, Debug, PartialEq)]
#[recite(returns = Mood)]
struct MoodOf {
    who: String,
}

#[derive(ReciteEffect)]
#[recite(immediate)]
struct PlayURLSound;

fn granted() -> Vec<DialogueArgument> {
    vec![
        DialogueArgument::Identifier("brass_key".to_owned()),
        DialogueArgument::String("gift".to_owned()),
        DialogueArgument::Integer(2),
        DialogueArgument::Identifier("on_edge".to_owned()),
    ]
}

#[test]
fn a_type_declares_its_schema_entry_and_the_enums_it_uses() {
    let mut schema = ReciteSchema::new();
    schema.declare_effect::<GrantItem>().expect("unique");
    schema.declare_effect::<PlayHTTPChime>().expect("unique");
    schema.declare_condition::<HasItem>().expect("unique");
    schema.declare_condition::<MoodOf>().expect("unique");
    let declared = schema.schema();

    let grant = &declared.effects["grant_item"];
    assert_eq!(
        grant.modes,
        BTreeSet::from([EffectMode::Immediate, EffectMode::Blocking])
    );
    let parameters = grant
        .params
        .iter()
        .map(|parameter| (parameter.name.as_str(), parameter.type_ref.clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        parameters,
        [
            ("item", SchemaTypeRef::Registry("item".to_owned())),
            ("type", SchemaTypeRef::String),
            ("count", SchemaTypeRef::Int),
            ("mood", SchemaTypeRef::Enum("mood".to_owned())),
        ]
    );
    assert_eq!(
        declared.effects["chime"].modes,
        BTreeSet::from([EffectMode::Deferred])
    );
    assert_eq!(
        declared.conditions["has_item"].returns,
        ConditionReturnType::Bool
    );
    assert_eq!(
        declared.conditions["mood_of"].returns,
        ConditionReturnType::Enum("mood".to_owned())
    );
    let SchemaTypeDefinition::Enum(mood) = &declared.types["mood"];
    assert_eq!(
        mood.values,
        BTreeSet::from(["calm".to_owned(), "on_edge".to_owned()])
    );
}

#[test]
fn the_declared_schema_survives_an_export() {
    let mut schema = ReciteSchema::new();
    schema
        .schema_mut()
        .registries
        .insert("item".to_owned(), Default::default());
    schema.declare_effect::<GrantItem>().expect("unique");
    schema.declare_condition::<MoodOf>().expect("unique");
    let json = schema.export_json().expect("valid schema");
    let report = load_schema_manifest_str("schema.json", &json);
    assert_eq!(
        report.schema.as_ref(),
        Some(schema.schema()),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn arguments_become_fields_in_order() {
    assert_eq!(
        GrantItem::decode(&granted()),
        Ok(GrantItem {
            item: ItemId("brass_key".to_owned()),
            r#type: "gift".to_owned(),
            amount: 2,
            mood: Mood::Tense,
        })
    );
    assert_eq!(PlayHTTPChime::decode(&[]), Ok(PlayHTTPChime));
}

#[test]
fn arguments_from_another_schema_version_are_refused_by_name() {
    assert_eq!(
        GrantItem::decode(&granted()[..3]),
        Err(ReciteArgumentError::Count {
            expected: 4,
            found: 3
        })
    );
    let mut removed_mood = granted();
    removed_mood[3] = DialogueArgument::Identifier("elated".to_owned());
    let error = GrantItem::decode(&removed_mood).expect_err("no such mood");
    assert_eq!(
        error.to_string(),
        "argument `mood` can't be Identifier(\"elated\")"
    );
}

#[test]
fn a_condition_answers_with_the_schema_value() {
    assert_eq!(true.into_value(), ConditionValue::Bool(true));
    assert_eq!(
        Mood::Tense.into_value(),
        ConditionValue::EnumVariant("on_edge".to_owned())
    );
}

#[test]
fn two_types_cannot_share_a_name() {
    #[derive(ReciteEffect)]
    #[recite(name = "grant_item", immediate)]
    struct Other;

    mod elsewhere {
        #[derive(recite_bevy::ReciteSymbols)]
        pub(super) enum Mood {
            Bored,
        }
    }

    #[derive(ReciteCondition)]
    struct Bored {
        mood: elsewhere::Mood,
    }

    let bored = [DialogueArgument::Identifier("bored".to_owned())];
    assert!(matches!(
        Bored::decode(&bored),
        Ok(Bored {
            mood: elsewhere::Mood::Bored
        })
    ));
    let mut schema = ReciteSchema::new();
    schema.declare_effect::<GrantItem>().expect("first");
    let effect = schema
        .declare_effect::<Other>()
        .expect_err("duplicate effect");
    assert_eq!(
        (effect.kind, effect.name.as_str()),
        ("effect", "grant_item")
    );
    let mood = schema
        .declare_condition::<Bored>()
        .expect_err("another mood");
    assert_eq!((mood.kind, mood.name.as_str()), ("enum", "mood"));
}

#[test]
fn a_run_of_capitals_is_one_word() {
    assert_eq!(PlayURLSound::NAME, "play_url_sound");
}
