use recite_core::schema::{ProjectSchema, SchemaSource};

use super::{BindingsError, Item, godot, unity};

pub(super) fn schema(source: &str) -> ProjectSchema {
    let (source, _warnings) = SchemaSource::load_str(
        "schema.toml",
        &format!("schema_version = 1\n[producer]\nid = \"tests\"\n{source}"),
    )
    .into_result()
    .expect("loads");
    source.schema().clone()
}

#[test]
fn an_effect_becomes_a_struct_with_a_field_for_each_argument() {
    let schema = schema(
        r#"
        [registries.item]
        values = ["lamp"]
        [effects.give_item]
        modes = ["blocking"]
        params = [{ name = "item", type = "registry:item" }, { name = "how-many", type = "int" }]
        "#,
    );
    let generated = unity(&schema, Some("Game.Dialogue")).expect("generates");
    let (_, body) = generated.split_once("namespace ").expect("has a namespace");
    assert_eq!(
        body,
        r#"Game.Dialogue
{
    public struct GiveItemEffect : IReciteEffect
    {
        public string Item;
        public long HowMany;

        string IReciteEffect.Name => "give_item";

        int IReciteEffect.ArgumentCount => 2;

        void IReciteEffect.Read(ReciteArguments arguments)
        {
            Item = arguments.String(0);
            HowMany = arguments.Int(1);
        }
    }
}
"#
    );
}

#[test]
fn an_enum_value_keeps_its_number_when_another_is_added() {
    let before = unity(
        &schema("[types.mood]\nkind = \"enum\"\nvalues = [\"calm\"]\n"),
        None,
    );
    let after = unity(
        &schema("[types.mood]\nkind = \"enum\"\nvalues = [\"angry\", \"calm\"]\n"),
        None,
    );
    let calm = |generated: Result<String, BindingsError>| {
        let generated = generated.expect("generates");
        let line = generated.lines().find(|line| line.contains("Calm = "));
        line.expect("declares it").to_owned()
    };
    assert_eq!(calm(before), calm(after));
}

#[test]
fn an_effect_and_a_condition_can_share_a_name() {
    let schema = schema(
        "[effects.trade]\nmodes = [\"immediate\"]\n[conditions.trade]\nreturns = \"bool\"\n",
    );
    let generated = unity(&schema, None).expect("generates");
    assert!(generated.contains("struct TradeEffect : IReciteEffect"));
    assert!(generated.contains("struct TradeCondition : IReciteCondition<bool>"));
}

#[test]
fn names_that_become_the_same_stop_generation() {
    let schema = schema(
        "[effects.give_item]\nmodes = [\"immediate\"]\n[effects.giveItem]\nmodes = [\"immediate\"]\n",
    );
    assert_eq!(
        unity(&schema, None),
        Err(BindingsError::Clash {
            name: "GiveItemEffect".to_owned(),
            first: Item::Effect("giveItem".to_owned()),
            second: Item::Effect("give_item".to_owned()),
        })
    );
}

#[test]
fn a_field_cannot_hide_what_every_type_has() {
    let schema = schema(
        "[effects.log]\nmodes = [\"immediate\"]\nparams = [{ name = \"to_string\", type = \"bool\" }]\n",
    );
    assert_eq!(
        unity(&schema, None).expect_err("refused").to_string(),
        "a member of every C# type and parameter `to_string` of effect `log` are both called \
         `ToString` in code; rename one or give it a `code_name`"
    );
}

#[test]
fn a_namespace_has_to_be_one() {
    assert_eq!(
        unity(&ProjectSchema::empty_v1(), Some("Game Dialogue")),
        Err(BindingsError::Namespace("Game Dialogue".to_owned()))
    );
}

#[test]
fn a_godot_script_declares_what_the_addon_reads() {
    let schema = schema(
        r#"
        [types.mood]
        kind = "enum"
        values = ["calm", "wide awake"]
        [speakers.old-hazel]
        [effects.give_item]
        modes = ["blocking"]
        params = [{ name = "item", type = "string" }, { name = "howMany", type = "int" }]
        [conditions.feels]
        params = [{ name = "mood", type = "enum:mood" }]
        returns = "bool"
        [conditions.mood_now]
        returns = "enum:mood"
        "#,
    );
    let generated = godot(&schema, "scripts/dialogue_calls.gd").expect("generates");
    let (_, script) = generated.split_once('\n').expect("has a header");
    assert_eq!(
        script,
        r#"class_name DialogueCalls
extends RefCounted

enum Mood {
	CALM = -1292795114,
	WIDE_AWAKE = 707265477,
}

const MOOD_NAMES := {
	Mood.CALM: "calm",
	Mood.WIDE_AWAKE: "wide awake",
}


class Speakers:
	extends RefCounted
	const OLD_HAZEL := "old-hazel"


class GiveItemEffect:
	extends RefCounted
	const EFFECT := "give_item"
	const PARAMETERS := {
		"item": TYPE_STRING,
		"how_many": TYPE_INT,
	}
	var item: String
	var how_many: int


class FeelsCondition:
	extends RefCounted
	const CONDITION := "feels"
	const RETURNS := TYPE_BOOL
	const PARAMETERS := {
		"mood": MOOD_NAMES,
	}
	var mood: Mood


class MoodNowCondition:
	extends RefCounted
	const CONDITION := "mood_now"
	const RETURNS := MOOD_NAMES
	const PARAMETERS := {}
"#
    );
}

#[test]
fn a_godot_script_cannot_reuse_the_engines_names() {
    let refused = |source: &str, path: &str| {
        let refused = godot(&schema(source), path).expect_err("refused");
        refused.to_string()
    };
    assert_eq!(
        refused(
            "[types.color]\nkind = \"enum\"\nvalues = [\"red\"]\n",
            "calls.gd"
        ),
        "one of Godot's own types and type `color` are both called `Color` in code; rename one or \
         give it a `code_name`"
    );
    assert_eq!(
        refused(
            "[effects.log]\nmodes = [\"immediate\"]\nparams = [{ name = \"class\", type = \"bool\" }]\n",
            "calls.gd"
        ),
        "a word GDScript reserves and parameter `class` of effect `log` are both called \
         `class` in code; rename one or give it a `code_name`"
    );
    assert!(refused("", "scripts/node.gd").contains("the file `scripts/node.gd`"));
}

/// The last line declaring something in `generated`, for a schema with one string parameter.
fn field(generate: fn(&ProjectSchema) -> String, parameter: &str) -> String {
    let generated = generate(&schema(&format!(
        "[effects.log]\nmodes = [\"immediate\"]\nparams = [{{ name = \"{parameter}\", type = \"string\" }}]\n"
    )));
    let line = generated
        .lines()
        .find(|line| line.contains("public string ") || line.contains("var "));
    line.expect("declares the field").trim().to_owned()
}

#[test]
fn a_field_keeps_every_letter_mark_and_digit_of_its_name() {
    for (parameter, csharp, gdscript) in [
        ("prénom", "Prénom", "prénom"),
        ("Имя.Героя", "ИмяГероя", "имя_героя"),
        ("हिन्दी_नाम", "हिन्दीनाम", "हिन्दी_नाम"),
        ("सामान१", "सामान१", "सामान१"),
        ("می\u{200c}خواهم", "می\u{200c}خواهم", "می\u{200c}خواهم"),
        ("鍵の数", "鍵の数", "鍵の数"),
        ("キー・箱", "キー箱", "キー_箱"),
        ("ქართული", "ქართული", "ქართული"),
        ("ᏣᎳᎩ", "ᏣᎳᎩ", "ᏣᎳᎩ"),
    ] {
        assert_eq!(
            field(|schema| unity(schema, None).expect("generates"), parameter),
            format!("public string {csharp};")
        );
        assert_eq!(
            field(
                |schema| godot(schema, "calls.gd").expect("generates"),
                parameter
            ),
            format!("var {gdscript}: String")
        );
    }
}

#[test]
fn a_godot_enum_is_told_apart_from_a_variable_without_capitals() {
    let schema = schema(
        "[types.\"鍵\"]\nkind = \"enum\"\nvalues = [\"金\"]\n[effects.\"渡す\"]\nmodes = [\"immediate\"]\n\
         params = [{ name = \"鍵\", type = \"enum:鍵\" }]\n",
    );
    let generated = godot(&schema, "calls.gd").expect("generates");
    assert!(generated.contains("enum 鍵Type {"));
    assert!(generated.contains("var 鍵: 鍵Type"));
}

#[test]
fn names_that_look_the_same_stop_generation() {
    for values in [r#""clé", "cle\u0301""#, r#""میدهد", "می\u200Cدهد""#] {
        let schema = schema(&format!(
            "[types.key]\nkind = \"enum\"\nvalues = [{values}]\n"
        ));
        for generated in [unity(&schema, None), godot(&schema, "calls.gd")] {
            assert!(
                matches!(generated, Err(BindingsError::Clash { .. })),
                "{generated:?}"
            );
        }
    }
}

#[test]
fn a_letter_csharp_refuses_asks_for_a_code_name() {
    let schema = schema("[speakers.\"𠮷野\"]\n");
    assert_eq!(
        unity(&schema, None).expect_err("refused").to_string(),
        "speaker `𠮷野` needs a `code_name`, because C# names can't contain `𠮷`"
    );
    godot(&schema, "calls.gd").expect("Godot takes it");
}

#[test]
fn a_namespace_can_be_in_any_script() {
    for namespace in ["खेल.संवाद", "Игра.Диалог"] {
        unity(&ProjectSchema::empty_v1(), Some(namespace)).expect("generates");
    }
}

#[test]
fn a_code_name_replaces_the_schema_name_in_code_only() {
    let schema = schema(
        "[types.\"鍵\"]\nkind = \"enum\"\nvalues = [\"金\", \"銀\"]\ncode_name = \"key_kind\"\n\
         value_code_names = { \"金\" = \"gold\" }\n\
         [speakers.\"𠮷野\"]\ncode_name = \"yoshino\"\n\
         [conditions.\"鍵がある\"]\ncode_name = \"has_key\"\n\
         params = [{ name = \"種類\", type = \"enum:鍵\", code_name = \"kind\" }]\n\
         [effects.\"渡す\"]\nmodes = [\"immediate\"]\ncode_name = \"give\"\n",
    );
    let csharp = unity(&schema, None).expect("generates");
    for expected in [
        "public enum KeyKind",
        "Gold = ",
        "銀 = ",
        "public const string Yoshino = \"𠮷野\";",
        "public struct HasKeyCondition",
        "\"鍵がある\"",
        "public KeyKind Kind;",
        "public struct GiveEffect",
        "\"渡す\"",
    ] {
        assert!(csharp.contains(expected), "{expected}\n{csharp}");
    }
    let gdscript = godot(&schema, "calls.gd").expect("generates");
    for expected in [
        "enum KeyKind {",
        "GOLD = ",
        "const YOSHINO := \"𠮷野\"",
        "class HasKeyCondition:",
        "var kind: KeyKind",
        "class GiveEffect:",
        "\"渡す\"",
    ] {
        assert!(gdscript.contains(expected), "{expected}\n{gdscript}");
    }
}
