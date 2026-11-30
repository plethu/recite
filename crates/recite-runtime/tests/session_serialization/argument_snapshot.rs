use recite_core::{ScalarValue, compiled::CompiledArgument};
use recite_runtime::ConditionArgument;

use super::*;

fn every_argument() -> [DialogueArgument; 5] {
    [
        DialogueArgument::Identifier("hazel".to_owned()),
        DialogueArgument::String("north gate".to_owned()),
        DialogueArgument::Integer(i64::MAX),
        DialogueArgument::Float(0.5),
        DialogueArgument::Boolean(true),
    ]
}

#[test]
fn argument_snapshots_keep_the_adjacently_tagged_wire_form() {
    let snapshots = every_argument()
        .iter()
        .map(DialogueArgumentSnapshot::from)
        .collect::<Vec<_>>();

    assert_eq!(
        serde_json::to_value(&snapshots).expect("snapshot serialises"),
        serde_json::json!([
            {"type": "identifier", "value": "hazel"},
            {"type": "string", "value": "north gate"},
            {"type": "integer", "value": i64::MAX},
            {"type": "float", "value": 0.5},
            {"type": "boolean", "value": true},
        ])
    );
    let restored = snapshots
        .into_iter()
        .map(DialogueArgument::from)
        .collect::<Vec<_>>();
    assert_eq!(restored, every_argument());
}

#[test]
fn compiled_and_borrowed_arguments_convert_to_the_same_value() {
    let compiled = [
        CompiledArgument::Identifier("hazel".to_owned()),
        CompiledArgument::Value(ScalarValue::String("north gate".to_owned())),
        CompiledArgument::Value(ScalarValue::Integer(i64::MAX)),
        CompiledArgument::Value(ScalarValue::Float(0.5)),
        CompiledArgument::Value(ScalarValue::Boolean(true)),
    ];
    let owned = compiled
        .iter()
        .map(DialogueArgument::from)
        .collect::<Vec<_>>();
    assert_eq!(owned, every_argument());

    for (compiled, owned) in compiled.iter().zip(&owned) {
        assert_eq!(
            ConditionArgument::from(compiled),
            ConditionArgument::from(owned)
        );
        assert_eq!(
            &DialogueArgument::from(ConditionArgument::from(owned)),
            owned
        );
    }
}
