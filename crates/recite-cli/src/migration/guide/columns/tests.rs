use super::*;

#[test]
fn common_column_names_are_guessed_without_using_one_twice() {
    let fields = ["Node", "Line Text", "line_id", "Character", "Next"].map(str::to_owned);
    assert_eq!(guess(&fields), [None, Some(0), Some(2), Some(3), Some(4)]);
    let fields = ["text", "line"].map(str::to_owned);
    assert_eq!(guess(&fields), [Some(0), None, None, None, None]);
}

#[test]
fn the_chosen_columns_become_a_mapping() {
    let fields = ["node", "text", "who"].map(str::to_owned);
    let mapping = mapping(&fields, [Some(1), Some(0), None, Some(2), None]);
    let mut expected = FieldMapping::new("node", "text");
    expected.speaker = Some("who".to_owned());
    assert_eq!(mapping, expected);
}
