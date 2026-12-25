use super::super::tests::schema;
use super::{BindingsError, Item, typescript};

#[test]
fn a_module_has_a_handler_for_each_call() {
    let schema = schema(
        r#"
        [types.mood]
        kind = "enum"
        values = ["calm", "wide-awake"]
        [speakers.old-hazel]
        [effects.give_item]
        modes = ["blocking"]
        params = [{ name = "item", type = "string" }, { name = "how-many", type = "int" }]
        [conditions.mood_now]
        returns = "enum:mood"
        "#,
    );
    let generated = typescript(&schema).expect("generates");
    let (_, module) = generated.split_once("\n\n").expect("has a header");
    assert_eq!(
        module,
        r#"import { bindCondition, bindEffect } from "@plethu/recite-runtime";
import type { EffectHandler, Handlers } from "@plethu/recite-runtime";

export const Mood = {
  calm: "calm",
  wideAwake: "wide-awake",
} as const;
export type Mood = (typeof Mood)[keyof typeof Mood];

export const Speakers = {
  oldHazel: "old-hazel",
} as const;

export interface GiveItemEffect {
  item: string;
  howMany: number;
}

export interface ConditionHandlers {
  moodNow: () => Mood;
}

export interface EffectHandlers {
  giveItem: EffectHandler<GiveItemEffect>;
}

export interface DialogueHandlers {
  conditions: ConditionHandlers;
  effects: EffectHandlers;
}

export function dialogueHandlers(handlers: DialogueHandlers): Handlers {
  return {
    conditions: [
      bindCondition({
        name: "mood_now",
        count: 0,
        read: () => undefined,
        handler: handlers.conditions.moodNow,
        owner: handlers.conditions,
      }),
    ],
    effects: [
      bindEffect({
        name: "give_item",
        count: 2,
        read: (args) => ({
          item: args.string(0),
          howMany: args.int(1),
        }),
        handler: handlers.effects.giveItem,
        owner: handlers.effects,
      }),
    ],
  };
}
"#
    );
}

#[test]
fn a_module_imports_only_what_it_uses() {
    let effects_only = schema("[effects.fade]\nmodes = [\"immediate\"]\n");
    let generated = typescript(&effects_only).expect("generates");
    assert!(!generated.contains("bindCondition"));
    assert!(generated.contains("interface DialogueHandlers {\n  effects: EffectHandlers;\n}"));
    assert!(generated.contains("    conditions: [],\n"));

    let nothing = typescript(&schema("")).expect("generates");
    assert!(nothing.contains("import type { Handlers } from"));
    assert!(nothing.contains("dialogueHandlers(): Handlers"));
}

#[test]
fn an_effect_and_a_condition_can_share_a_name() {
    let schema = schema(
        "[effects.trade]\nmodes = [\"immediate\"]\nparams = [{ name = \"item\", type = \"string\" }]\n\
         [conditions.trade]\nreturns = \"bool\"\nparams = [{ name = \"item\", type = \"string\" }]\n",
    );
    let generated = typescript(&schema).expect("generates");
    assert!(generated.contains("interface TradeEffect "));
    assert!(generated.contains("interface TradeCondition "));
}

#[test]
fn a_handler_cannot_have_the_name_of_an_object_member() {
    let schema = schema("[effects.to_string]\nmodes = [\"immediate\"]\n");
    assert_eq!(
        typescript(&schema),
        Err(BindingsError::Clash {
            name: "toString".to_owned(),
            first: "a member of every JavaScript object".into(),
            second: Item::Effect("to_string".to_owned()),
        })
    );
}

#[test]
fn a_name_starts_in_lower_case() {
    for (name, member) in [
        ("give_item", "giveItem"),
        ("GiveItem", "giveItem"),
        ("HTTPGet", "httpGet"),
        ("ID", "id"),
        ("Имя.Героя", "имяГероя"),
        ("鍵の数", "鍵の数"),
        ("𠮷野", "𠮷野"),
    ] {
        let schema = schema(&format!("[speakers.\"{name}\"]\n"));
        let generated = typescript(&schema).expect("generates");
        assert!(
            generated.contains(&format!("  {member}: \"{name}\",\n")),
            "{name}\n{generated}"
        );
    }
}

#[test]
fn a_code_name_replaces_the_schema_name_in_code_only() {
    let schema = schema(
        "[types.\"鍵\"]\nkind = \"enum\"\nvalues = [\"金\", \"銀\"]\ncode_name = \"key_kind\"\n\
         value_code_names = { \"金\" = \"gold\" }\n\
         [effects.\"渡す\"]\nmodes = [\"immediate\"]\ncode_name = \"give\"\n\
         params = [{ name = \"種類\", type = \"enum:鍵\", code_name = \"kind\" }]\n",
    );
    let generated = typescript(&schema).expect("generates");
    for expected in [
        "export const KeyKind = {\n  gold: \"金\",\n  銀: \"銀\",\n}",
        "export interface GiveEffect {\n  kind: KeyKind;\n}",
        "  give: EffectHandler<GiveEffect>;",
        "name: \"渡す\",",
        "kind: args.oneOf(0, KeyKind),",
        "handler: handlers.effects.give,",
    ] {
        assert!(generated.contains(expected), "{expected}\n{generated}");
    }
}

#[test]
fn a_long_type_is_broken_where_prettier_breaks_it() {
    let schema = schema("[types.knowledge_domain]\nkind = \"enum\"\nvalues = [\"law\"]\n");
    let generated = typescript(&schema).expect("generates");
    assert!(generated.contains(
        "export type KnowledgeDomain =\n  (typeof KnowledgeDomain)[keyof typeof KnowledgeDomain];\n"
    ));
}
