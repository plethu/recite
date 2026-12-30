use super::*;

#[test]
fn words_are_quoted_only_when_a_shell_would_split_or_expand_them() {
    assert_eq!(word("story/north.twee"), "story/north.twee");
    assert_eq!(word("Élodie's room.yarn"), r#""Élodie's room.yarn""#);
    assert_eq!(word("$HOME"), r#""\$HOME""#);
    assert_eq!(word("=mill"), r#""=mill""#);
    assert_eq!(word("=mill-yarn"), r#""=mill-yarn""#);
    assert_eq!(word("Élodie's room!"), r"'Élodie'\''s room!'");
    assert_eq!(word(""), r#""""#);
}
