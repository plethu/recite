#![cfg(test)]

use recite_core::ast::EffectMode;
use recite_core::lexical::{
    PlaceholderSuggestion, SPEAKER_FIELD, is_placeholder_name, is_symbol, suggest_placeholder_name,
};
use recite_core::schema::{
    ConditionReturnType, MetadataContextSelector, MetadataTarget, SchemaTypeRef,
};

#[test]
fn effect_modes_round_trip_through_their_source_spelling() {
    let spellings = EffectMode::ALL.map(EffectMode::as_str);
    assert_eq!(spellings, ["deferred", "immediate", "blocking"]);
    for mode in EffectMode::ALL {
        assert_eq!(mode.to_string(), mode.as_str());
        assert_eq!(mode.as_str().parse::<EffectMode>(), Ok(mode));
    }

    let error = "Deferred"
        .parse::<EffectMode>()
        .expect_err("spelling is case-sensitive");
    assert_eq!(error.kind(), "effect mode");
    assert_eq!(error.found(), "Deferred");
    assert_eq!(error.to_string(), "unknown effect mode `Deferred`");
}

#[test]
fn metadata_targets_round_trip_through_their_manifest_spelling() {
    let spellings = MetadataTarget::ALL.map(MetadataTarget::as_str);
    assert_eq!(spellings, ["block", "choice", "line", "project"]);
    for target in MetadataTarget::ALL {
        assert_eq!(target.to_string(), target.as_str());
        assert_eq!(target.as_str().parse::<MetadataTarget>(), Ok(target));
    }
    assert!("scene".parse::<MetadataTarget>().is_err());
}

#[test]
fn schema_type_refs_round_trip_through_their_manifest_spelling() {
    let cases = [
        (SchemaTypeRef::String, "string"),
        (SchemaTypeRef::Symbol, "symbol"),
        (SchemaTypeRef::Int, "int"),
        (SchemaTypeRef::Float, "float"),
        (SchemaTypeRef::Bool, "bool"),
        (SchemaTypeRef::Speaker, "speaker"),
        (SchemaTypeRef::Enum("mood".to_owned()), "enum:mood"),
        (
            SchemaTypeRef::Registry("quest.ids".to_owned()),
            "registry:quest.ids",
        ),
        (
            SchemaTypeRef::Array(Box::new(SchemaTypeRef::Array(Box::new(
                SchemaTypeRef::Enum("mood".to_owned()),
            )))),
            "array:array:enum:mood",
        ),
    ];
    for (type_ref, spelling) in cases {
        assert_eq!(type_ref.to_string(), spelling);
        assert_eq!(spelling.parse::<SchemaTypeRef>(), Ok(type_ref));
    }
}

#[test]
fn schema_type_refs_reject_malformed_spellings() {
    for spelling in [
        "",
        "enum",
        "enum:",
        "enum:1st",
        "enum:a:b",
        "registry:has space",
        "array:",
        "array:unknown",
        "list:int",
        "String",
    ] {
        let error = spelling
            .parse::<SchemaTypeRef>()
            .expect_err("malformed type reference");
        assert_eq!(error.kind(), "type reference");
        assert_eq!(error.found(), spelling);
    }
}

#[test]
fn schema_type_ref_array_nesting_is_bounded() {
    let deepest_accepted = format!("{}int", "array:".repeat(8));
    assert!(deepest_accepted.parse::<SchemaTypeRef>().is_ok());

    let too_deep = format!("{}int", "array:".repeat(9));
    assert!(too_deep.parse::<SchemaTypeRef>().is_err());
}

#[test]
fn condition_return_types_accept_only_bool_and_enum() {
    assert_eq!(ConditionReturnType::Bool.to_string(), "bool");
    assert_eq!(
        ConditionReturnType::Enum("mood".to_owned()).to_string(),
        "enum:mood"
    );
    assert_eq!(
        "enum:mood".parse::<ConditionReturnType>(),
        Ok(ConditionReturnType::Enum("mood".to_owned()))
    );
    assert_eq!(
        "bool".parse::<ConditionReturnType>(),
        Ok(ConditionReturnType::Bool)
    );
    for spelling in ["int", "array:enum:mood", "enum:"] {
        assert!(spelling.parse::<ConditionReturnType>().is_err());
    }
}

#[test]
fn metadata_context_selectors_round_trip_through_their_source_spelling() {
    let selectors = [
        (MetadataContextSelector::FieldSpeaker, "field:speaker"),
        (
            MetadataContextSelector::MetadataKey("quest.stage-2".to_owned()),
            "metadata:quest.stage-2",
        ),
    ];
    for (selector, spelling) in selectors {
        let key = selector.header_field().to_owned();
        assert!(spelling.ends_with(&format!(":{key}")));
        assert_eq!(selector.to_string(), spelling);
        assert_eq!(spelling.parse::<MetadataContextSelector>(), Ok(selector));
    }

    assert_eq!(
        MetadataContextSelector::FieldSpeaker.header_field(),
        SPEAKER_FIELD
    );

    for spelling in [
        "",
        "field:id",
        "metadata",
        "metadata:",
        "metadata:1st",
        "metadatamood",
        "Field:speaker",
    ] {
        let error = spelling
            .parse::<MetadataContextSelector>()
            .expect_err("not a selector spelling");
        assert_eq!(error.kind(), "metadata context selector");
        assert_eq!(error.found(), spelling);
    }
}

#[test]
fn symbols_allow_dots_and_dashes_after_a_letter_or_underscore() {
    for symbol in ["a", "_hidden", "quest.stage-2", "A_b"] {
        assert!(is_symbol(symbol), "{symbol} should be a symbol");
    }
    for value in ["", "1st", "-x", ".x", "has space", "a:b", "é"] {
        assert!(!is_symbol(value), "{value} should not be a symbol");
    }
}

#[test]
fn placeholder_names_have_no_capitals_dots_or_dashes() {
    for name in [
        "n",
        "player_name",
        "item2",
        "prénom",
        "имя_героя",
        "鍵の数",
        "हिन्दी",
        "ᏣᎳᎩ",
    ] {
        assert!(is_placeholder_name(name), "{name} should be a placeholder");
    }
    for value in [
        "",
        "Name",
        "_name",
        "2x",
        "player-name",
        "player.name",
        "Имя",
        "cle\u{301}",
        "🦊",
    ] {
        assert!(
            !is_placeholder_name(value),
            "{value} should not be a placeholder"
        );
    }
}

#[test]
fn an_invalid_placeholder_name_suggests_the_closest_valid_one() {
    let respelled = |name: &str| Some(PlaceholderSuggestion::Respelled(name.to_owned()));
    let same = |name: &str| Some(PlaceholderSuggestion::LooksTheSame(name.to_owned()));
    for (value, expected) in [
        ("Name", respelled("name")),
        ("_name", respelled("name")),
        (" player-name ", respelled("player_name")),
        ("Имя.Героя", respelled("имя_героя")),
        ("鍵１", respelled("鍵1")),
        ("cle\u{301}", same("clé")),
        ("Cle\u{301}", respelled("clé")),
        ("name", None),
        ("2x", None),
        ("na\u{200b}me", None),
        ("", None),
    ] {
        assert_eq!(suggest_placeholder_name(value), expected, "{value:?}");
    }
}
