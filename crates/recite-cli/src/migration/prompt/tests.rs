use std::io::Cursor;

use super::*;
use crate::i18n::UiLocale;

fn messages() -> Messages {
    Messages::load(&UiLocale::default()).expect("default catalog")
}

/// Answers `input` line by line and returns what the prompt wrote.
fn asked<T>(input: &str, ask: impl FnOnce(&mut Prompt<'_>) -> T) -> (T, String) {
    let messages = messages();
    let mut input = Cursor::new(input.as_bytes().to_vec());
    let mut output = Vec::new();
    let answer = ask(&mut Prompt::new(&mut input, &mut output, &messages));
    (answer, String::from_utf8(output).expect("utf-8 output"))
}

#[test]
fn enter_takes_the_default_and_other_answers_are_asked_again() {
    let (answer, output) = asked("\n", |prompt| prompt.confirm("write?", false));
    assert_eq!(answer.expect("answered"), Some(false));
    assert_eq!(output, "write? [no] > ");

    let (answer, output) = asked("maybe\nYes\n", |prompt| prompt.confirm("write?", false));
    assert_eq!(answer.expect("answered"), Some(true));
    assert_eq!(output, "write? [no] >   enter yes or no\nwrite? [no] > ");

    let items = ["docks.yarn", "intro.yarn", "market.yarn"].map(str::to_owned);
    let (answer, output) = asked("\n", |prompt| prompt.choose("which?", &items, 1));
    assert_eq!(answer.expect("answered"), Some(1));
    assert_eq!(output, "which? [2: intro.yarn] > ");
    let (answer, output) = asked("4\n3\n", |prompt| prompt.choose("which?", &items, 0));
    assert_eq!(answer.expect("answered"), Some(2));
    assert!(output.contains("enter a number from 1 to 3"), "{output}");
}

#[test]
fn several_numbers_come_back_once_each_in_list_order() {
    let (answer, output) = asked("\n3, 1 3\n", |prompt| prompt.choose_many("which?", 3));
    assert_eq!(answer.expect("answered"), Some(vec![0, 2]));
    assert!(
        output.contains("enter one or more numbers from 1 to 3"),
        "{output}"
    );
}

#[test]
fn zero_chooses_none_and_enter_keeps_the_default() {
    let fields = ["node", "who"].map(str::to_owned);
    let (answer, _) = asked("0\n", |prompt| {
        prompt.choose_or_none("speaker", &fields, Some(1))
    });
    assert_eq!(answer.expect("answered"), Some(None));
    let (answer, output) = asked("\n", |prompt| {
        prompt.choose_or_none("speaker", &fields, None)
    });
    assert_eq!(answer.expect("answered"), Some(None));
    assert_eq!(output, "speaker [0: none] > ");
}

#[test]
fn the_end_of_input_stops_the_questions() {
    let (answer, output) = asked("", |prompt| prompt.text("folder:", Some("story")));
    assert_eq!(answer.expect("answered"), None);
    assert_eq!(output, "folder: [story] > \n");
}

#[test]
fn lists_are_numbered_and_aligned_with_none_as_zero() {
    let items = (1..=10)
        .map(|number| format!("item {number}"))
        .collect::<Vec<_>>();
    let ((), output) = asked("", |prompt| prompt.list_or_none(&items).expect("listed"));
    let lines = output.lines().collect::<Vec<_>>();
    assert_eq!(lines[0], "   1  item 1");
    assert_eq!(lines[9], "  10  item 10");
    assert_eq!(lines[10], "   0  none");
}
