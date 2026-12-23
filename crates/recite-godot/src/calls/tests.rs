use recite_runtime::DialogueArgument;

use super::{CallType, Parameter, ValueType};

fn call() -> CallType {
    let moods = [("calm".to_owned(), 7), ("angry".to_owned(), 9)];
    let parameter = |field: &str, accepts| Parameter {
        field: field.to_owned(),
        accepts,
    };
    CallType {
        name: "greet".to_owned(),
        parameters: vec![
            parameter("who", ValueType::String),
            parameter("times", ValueType::Int),
            parameter("mood", ValueType::Enum(moods.into_iter().collect())),
        ],
    }
}

fn word(word: &str) -> DialogueArgument {
    DialogueArgument::Identifier(word.to_owned())
}

#[test]
fn an_enum_value_is_read_as_its_number() {
    let arguments = [word("hazel"), DialogueArgument::Integer(2), word("angry")];
    assert_eq!(
        call().read(&arguments),
        Ok(vec![
            word("hazel"),
            DialogueArgument::Integer(2),
            DialogueArgument::Integer(9)
        ])
    );
}

#[test]
fn arguments_for_another_schema_are_refused() {
    let read = |arguments: &[DialogueArgument]| call().read(arguments).expect_err("refused");
    let twice = DialogueArgument::Integer(2);
    assert_eq!(read(&[word("hazel")]), "expected 3 arguments, found 1");
    assert_eq!(
        read(&[word("hazel"), DialogueArgument::Float(2.5), word("calm")]),
        "`times` can't be 2.5"
    );
    assert_eq!(
        read(&[word("hazel"), twice, word("sleepy")]),
        "`mood` can't be `sleepy`"
    );
}
