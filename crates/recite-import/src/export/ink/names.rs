//! Names Ink accepts for the knots, functions and variables of an export, which share one
//! namespace.
use crate::export::names::{Grammar, Names};

/// Words Ink's expressions and statements read as something else, and the functions it defines.
pub(crate) const RESERVED: &[&str] = &[
    "CEILING",
    "CHOICE_COUNT",
    "CONST",
    "DONE",
    "END",
    "EXTERNAL",
    "FLOAT",
    "FLOOR",
    "INCLUDE",
    "INT",
    "LIST",
    "LIST_ALL",
    "LIST_COUNT",
    "LIST_INVERT",
    "LIST_MAX",
    "LIST_MIN",
    "LIST_RANDOM",
    "LIST_RANGE",
    "LIST_VALUE",
    "MAX",
    "MIN",
    "POW",
    "RANDOM",
    "READ_COUNT",
    "SEED_RANDOM",
    "TODO",
    "TURNS",
    "TURNS_SINCE",
    "VAR",
    // How Ink's compiler names negation.
    "_",
    "and",
    "else",
    "false",
    "function",
    "has",
    "hasnt",
    "mod",
    "not",
    "or",
    "ref",
    "return",
    "temp",
    "true",
];

pub(super) fn names() -> Names {
    Names::new(
        RESERVED,
        Grammar {
            starts: |character| is_letter(character) || character == '_',
            continues: is_name_character,
            start: '_',
            filler: '_',
        },
    )
}

/// `name`, or `kind` when Ink accepts none of the characters that tell it from another name.
pub(super) fn recognisable<'a>(name: &'a str, kind: &'a str) -> &'a str {
    let mut kept = name
        .chars()
        .filter(|&character| is_name_character(character));
    match kept.any(|character| character != '_') {
        true => name,
        false => kind,
    }
}

const fn is_name_character(character: char) -> bool {
    is_letter(character) || character == '_' || character.is_ascii_digit()
}

/// The ranges in Ink's `InkParser_CharacterRanges.cs`.
const fn is_letter(character: char) -> bool {
    matches!(character,
        'a'..='z' | 'A'..='Z' | '\u{80}'..='\u{24f}'
        | '\u{370}'..='\u{373}' | '\u{376}'..='\u{377}' | '\u{386}'
        | '\u{388}'..='\u{38a}' | '\u{38c}' | '\u{38e}'..='\u{3a1}' | '\u{3a3}'..='\u{481}'
        | '\u{48a}'..='\u{4ff}' | '\u{531}'..='\u{556}' | '\u{561}'..='\u{587}' | '\u{58f}'
        | '\u{590}'..='\u{6ff}' | '\u{3041}'..='\u{3096}' | '\u{30a0}'..='\u{30fc}'
        | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}
