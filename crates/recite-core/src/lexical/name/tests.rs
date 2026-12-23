use super::{NameProblem, check_name, is_name};

#[test]
fn names_can_be_in_any_script() {
    for name in [
        "a",
        "_hidden",
        "quest.stage-2",
        "clé",
        "ключ",
        "鍵がある",
        "열쇠",
        "مفتاح",
        "हिन्दी",
        "น้ำ",
        "𠮷野",
        "鍵_2",
    ] {
        assert_eq!(check_name(name), Ok(()), "{name}");
    }
}

#[test]
fn a_name_says_which_character_it_cannot_have() {
    for (name, offset, character) in [
        ("1st", 0, '1'),
        ("-x", 0, '-'),
        ("has space", 3, ' '),
        ("a:b", 1, ':'),
        ("🦊", 0, '🦊'),
        ("鍵\u{200b}", 3, '\u{200b}'),
        ("a\u{202e}b", 1, '\u{202e}'),
    ] {
        assert_eq!(
            check_name(name),
            Err(NameProblem::Character { offset, character }),
            "{name:?}"
        );
    }
    assert_eq!(check_name(""), Err(NameProblem::Empty));
}

#[test]
fn full_width_characters_name_their_ascii_form() {
    for (name, offset, character, ascii) in [
        ("ｓhop", 0, 'ｓ', 's'),
        ("鍵（", 3, '（', '('),
        ("鍵　", 3, '\u{3000}', ' '),
        ("鍵１", 3, '１', '1'),
    ] {
        assert_eq!(
            check_name(name),
            Err(NameProblem::FullWidth {
                offset,
                character,
                ascii
            }),
            "{name}"
        );
    }
}

#[test]
fn a_name_has_one_stored_form() {
    for (name, normalized) in [("cafe\u{301}", "café"), ("\u{fa19}", "\u{795e}")] {
        assert_eq!(
            check_name(name),
            Err(NameProblem::NotNormalized {
                normalized: normalized.to_owned()
            })
        );
        assert!(is_name(normalized));
    }
}

#[test]
fn joiners_are_allowed_where_the_script_needs_them() {
    for name in ["می\u{200c}خواهم", "ශ්\u{200d}රී", "क्\u{200d}ष"] {
        assert!(is_name(name), "{name:?}");
    }
    for name in ["a\u{200c}b", "鍵\u{200d}鍵", "می\u{200c}", "\u{200c}می"] {
        assert!(!is_name(name), "{name:?}");
    }
}
