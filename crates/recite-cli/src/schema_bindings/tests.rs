use recite_core::schema::{ProjectSchema, SchemaSource};

use super::{BindingsError, unity};

fn schema(source: &str) -> ProjectSchema {
    let report = SchemaSource::load_str(
        "schema.toml",
        &format!("schema_version = 1\n[producer]\nid = \"tests\"\n{source}"),
    );
    assert_eq!(report.diagnostics, []);
    report.source.expect("loads").schema().clone()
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
            first: "effect `giveItem`".to_owned(),
            second: "effect `give_item`".to_owned(),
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
        "a member of every C# type and parameter `to_string` of effect `log` would both be called \
         `ToString`; rename one in the schema"
    );
}

#[test]
fn a_namespace_has_to_be_one() {
    assert_eq!(
        unity(&ProjectSchema::empty_v1(), Some("Game Dialogue")),
        Err(BindingsError::Namespace("Game Dialogue".to_owned()))
    );
}
