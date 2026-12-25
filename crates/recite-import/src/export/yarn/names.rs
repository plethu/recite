//! Names Yarn Spinner accepts for the nodes, functions, commands, variables and tags of an export.
use std::collections::{BTreeMap, BTreeSet};

use icu_properties::props::{EnumeratedProperty, GeneralCategory, GeneralCategoryGroup};

/// Words Yarn's expressions read as something other than a function's name, and the functions it
/// defines itself.
pub(super) const FUNCTIONS: &[&str] = &[
    "always",
    "and",
    "as",
    "bool",
    "ceil",
    "dec",
    "decimal",
    "dice",
    "eq",
    "false",
    "floor",
    "format",
    "format_invariant",
    "gt",
    "gte",
    "has_any_content",
    "if",
    "inc",
    "int",
    "is",
    "lt",
    "lte",
    "max",
    "min",
    "neq",
    "not",
    "null",
    "number",
    "once",
    "or",
    "random",
    "random_range",
    "random_range_float",
    "round",
    "round_places",
    "string",
    "to",
    "true",
    "visited",
    "visited_count",
    "xor",
];
/// Words Yarn reads as part of its language at the start of a command.
pub(super) const COMMANDS: &[&str] = &[
    "case", "declare", "detour", "else", "elseif", "endenum", "endif", "endonce", "enum", "if",
    "jump", "local", "once", "return", "set", "stop",
];
/// Tags Yarn gives a meaning of its own.
pub(super) const TAGS: &[&str] = &["character", "nomarkup", "ordinal", "plural", "select"];

/// Gives each Recite name its Yarn name: the same one where Yarn accepts it and it's free.
pub(super) struct Names {
    taken: BTreeSet<String>,
    given: BTreeMap<String, String>,
    /// The names whose change has been reported.
    reported: BTreeSet<String>,
    grammar: Grammar,
}

/// The characters a name can have.
struct Grammar {
    starts: fn(char) -> bool,
    continues: fn(char) -> bool,
    /// Goes before a name whose first character can't start one.
    start: char,
}

impl Names {
    pub(super) fn new(reserved: &[&str]) -> Self {
        Self::with_grammar(
            reserved,
            Grammar {
                starts: is_name_start,
                continues: is_name_continue,
                start: '_',
            },
        )
    }

    pub(super) fn for_tags() -> Self {
        Self::with_grammar(
            TAGS,
            Grammar {
                starts: is_letter_or_digit,
                continues: |character| character == '_' || is_letter_or_digit(character),
                start: 't',
            },
        )
    }

    fn with_grammar(reserved: &[&str], grammar: Grammar) -> Self {
        Self {
            taken: reserved.iter().map(|&name| name.to_owned()).collect(),
            given: BTreeMap::new(),
            reported: BTreeSet::new(),
            grammar,
        }
    }

    pub(super) fn of(&mut self, name: &str) -> String {
        self.prefer(name, name)
    }

    /// The Yarn name for `name`, as close to `wanted` as Yarn allows.
    pub(super) fn prefer(&mut self, name: &str, wanted: &str) -> String {
        if let Some(given) = self.given.get(name) {
            return given.clone();
        }
        let free = self.take(wanted);
        self.given.insert(name.to_owned(), free.clone());
        free
    }

    /// A name nothing else has, for something the project doesn't name.
    pub(super) fn take(&mut self, wanted: &str) -> String {
        let base = self.accepted(wanted);
        let free = std::iter::once(base.clone())
            .chain((2..).map(|suffix| format!("{base}_{suffix}")))
            .find(|candidate| !self.taken.contains(candidate))
            .unwrap_or(base);
        self.taken.insert(free.clone());
        free
    }

    /// The Yarn name for `name` the first time it's asked about, if it had to change.
    pub(super) fn new_change(&mut self, name: &str) -> Option<String> {
        let given = self.of(name);
        (given != name && self.reported.insert(name.to_owned())).then_some(given)
    }

    pub(super) fn is_free(&self, name: &str) -> bool {
        self.accepted(name) == name && !self.taken.contains(name)
    }

    fn accepted(&self, name: &str) -> String {
        let mut accepted = name
            .chars()
            .map(|character| match (self.grammar.continues)(character) {
                true => character,
                false => '_',
            })
            .collect::<String>();
        if !accepted.starts_with(self.grammar.starts) {
            accepted.insert(0, self.grammar.start);
        }
        accepted
    }
}

/// `IDENTIFIER_HEAD` in Yarn Spinner's `YarnSpinnerLexer.g4`.
fn is_name_start(character: char) -> bool {
    matches!(character,
        'a'..='z' | 'A'..='Z' | '_'
        | '\u{a8}' | '\u{aa}' | '\u{ad}' | '\u{af}' | '\u{b2}'..='\u{b5}' | '\u{b7}'..='\u{ba}'
        | '\u{bc}'..='\u{be}' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}'
        | '\u{370}'..='\u{167f}' | '\u{1681}'..='\u{180d}' | '\u{180f}'..='\u{1dbf}'
        | '\u{1e00}'..='\u{1fff}' | '\u{200b}'..='\u{200d}' | '\u{202a}'..='\u{202e}'
        | '\u{203f}'..='\u{2040}' | '\u{2054}' | '\u{2060}'..='\u{20cf}'
        | '\u{2100}'..='\u{218f}' | '\u{2460}'..='\u{24ff}' | '\u{2776}'..='\u{2793}'
        | '\u{2c00}'..='\u{2dff}' | '\u{2e80}'..='\u{2fff}' | '\u{3004}'..='\u{3007}'
        | '\u{3021}'..='\u{302f}' | '\u{3031}'..='\u{d7ff}' | '\u{f900}'..='\u{fd3d}'
        | '\u{fd40}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fe1f}' | '\u{fe30}'..='\u{fe44}'
        | '\u{fe47}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
}

/// `IDENTIFIER_CHARACTER` in Yarn Spinner's `YarnSpinnerLexer.g4`.
fn is_name_continue(character: char) -> bool {
    is_name_start(character)
        || matches!(character,
            '0'..='9' | '\u{300}'..='\u{36f}' | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

/// C#'s `char.IsLetterOrDigit`, which Yarn Spinner reads tags with, one UTF-16 unit at a time.
pub(super) fn is_letter_or_digit(character: char) -> bool {
    character.len_utf16() == 1
        && GeneralCategoryGroup::Letter
            .union(GeneralCategoryGroup::DecimalNumber)
            .contains(GeneralCategory::for_char(character))
}
