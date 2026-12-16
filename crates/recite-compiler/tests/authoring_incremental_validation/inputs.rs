use super::*;

#[test]
fn input_placeholder_and_plural_edits_match_batch_validation() {
    let mut schema = ProjectSchema::empty_v1();
    schema.inputs.insert(
        "gold".to_owned(),
        recite_core::schema::InputDefinition::new(recite_core::ast::InterpolationType::Integer),
    );
    let a = ":: start default\n> @ffee6p8\n  Hello.\n-> END\n";
    for schema in [None, Some(schema)] {
        let mut kernel = schema.clone().map_or_else(AuthoringKernel::new, |schema| {
            AuthoringKernel::with_schema(schema).expect("valid schema")
        });
        for edited in [
            a.replace("Hello.", "{gold} gold."),
            a.replace("Hello.", "{missing} gold."),
            a.replace(
                "> @ffee6p8\n  Hello.",
                "> plural=gold @ffee6p8\n  One.\n  | {gold}.",
            ),
            a.replace(
                "> @ffee6p8\n  Hello.",
                "> plural=gone @ffee6p8\n  One.\n  | {gone}.",
            ),
            a.replace(
                "> @ffee6p8\n  Hello.",
                "> plural=gold @ffee6p8\n  One.\n  | {count}.",
            ),
            a.replace("> @ffee6p8\n  Hello.", "> @ffee6p8\n  One.\n  | {gold}."),
            a.replace(
                "> @ffee6p8\n  Hello.",
                "> plural=Bad @ffee6p8\n  One.\n  | Many.",
            ),
            a.replace("> @ffee6p8", "> plural=gold @ffee6p8"),
            a.to_owned(),
        ] {
            compare(&mut kernel, &[("a.recite", &edited)], schema.as_ref(), true);
        }
    }
}
