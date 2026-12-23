use proc_macro2::TokenStream;
use syn::{DeriveInput, parse_quote};

use crate::{call, id, symbols};

fn refusal(derived: syn::Result<TokenStream>) -> String {
    derived.expect_err("refused").to_string()
}

#[test]
fn an_effect_has_to_say_how_it_runs() {
    let input: DeriveInput = parse_quote!(
        struct Wave;
    );
    assert_eq!(
        refusal(call::effect(&input)),
        "say how the effect runs: `#[recite(immediate)]`, `#[recite(blocking)]` or `#[recite(deferred)]`"
    );
}

#[test]
fn options_belong_to_the_kind_of_call_they_are_on() {
    let effect: DeriveInput = parse_quote!(
        #[recite(immediate, returns = Mood)]
        struct Wave;
    );
    assert_eq!(
        refusal(call::effect(&effect)),
        "expected `name`, `immediate`, `blocking` or `deferred`"
    );
    let condition: DeriveInput = parse_quote!(
        #[recite(blocking)]
        struct Friendly;
    );
    assert_eq!(
        refusal(call::condition(&condition)),
        "expected `name` or `returns`"
    );
}

#[test]
fn arguments_need_names() {
    let expected = "expected a struct with named fields, one for each argument, or a unit struct";
    let tuple: DeriveInput = parse_quote!(
        struct Owns(String);
    );
    assert_eq!(refusal(call::condition(&tuple)), expected);
    let choice: DeriveInput = parse_quote!(
        enum Owns {
            Lamp,
        }
    );
    assert_eq!(refusal(call::condition(&choice)), expected);
}

#[test]
fn a_generic_struct_is_not_one_schema_entry() {
    let input: DeriveInput = parse_quote!(
        struct Owns<T> {
            item: T,
        }
    );
    assert_eq!(
        refusal(call::condition(&input)),
        "effects and conditions can't be generic: each is one schema entry"
    );
}

#[test]
fn an_id_names_its_registry_and_wraps_one_value() {
    let unnamed: DeriveInput = parse_quote!(
        struct ItemId(String);
    );
    assert_eq!(
        refusal(id::derive(&unnamed)),
        "name the registry its IDs are in: `#[recite(name = \"item\")]`"
    );
    let named_field: DeriveInput = parse_quote!(
        #[recite(name = "item")]
        struct ItemId {
            id: String,
        }
    );
    assert_eq!(
        refusal(id::derive(&named_field)),
        "expected a struct around one `String`, such as `struct ItemId(String);`"
    );
}

#[test]
fn a_schema_enum_has_plain_variants_with_different_values() {
    let fields: DeriveInput = parse_quote!(
        enum Mood {
            Calm(u8),
        }
    );
    assert_eq!(
        refusal(symbols::derive(&fields)),
        "a schema enum's variants can't have fields"
    );
    let same: DeriveInput = parse_quote!(
        enum Mood {
            Calm,
            #[recite(name = "calm")]
            Serene,
        }
    );
    assert_eq!(
        refusal(symbols::derive(&same)),
        "another variant is already called `calm`"
    );
}
