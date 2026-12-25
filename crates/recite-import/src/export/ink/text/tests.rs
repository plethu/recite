use super::{Place, Project, dialogue, float, string, tag};

/// Declares `slow`, and keeps every placeholder's name.
struct Tags;

impl Project for Tags {
    fn declares_tag(&self, name: &str) -> bool {
        name == "slow"
    }

    fn is_new_tag(&mut self, _: &str) -> bool {
        true
    }

    fn placeholder(&mut self, name: &str) -> String {
        name.to_owned()
    }
}

fn written(text: &str, place: Place) -> String {
    dialogue(text, place, &mut Tags).text
}

#[test]
fn what_ink_reads_as_syntax_is_escaped() {
    assert_eq!(
        written(r"a -> b <- c <> d // e /* f # g | h \{i\} {j}", Place::Line),
        r"a -\> b <\- c <\> d /\/ e /\* f \# g \| h \{i\} {j}"
    );
    for start in ["* a", "+ a", "- a", "= a", "(a)", "VAR a", "TODO: a"] {
        assert_eq!(written(start, Place::Line), format!("\\{start}"));
        assert_eq!(written(start, Place::Echo), format!("\\{start}"));
        assert_eq!(written(start, Place::Choice), start);
    }
}

#[test]
fn ink_never_skips_to_a_statement_or_past_a_blank_text() {
    for place in [Place::Line, Place::Choice, Place::Echo] {
        for start in ["~ a", " ~ a", " - a", "\t* a", " "] {
            assert_eq!(written(start, place), format!("\\{start}"));
        }
        assert_eq!(written("\n- a", place), r"\ - a");
    }
    assert_eq!(string("~ a"), r#""\~ a""#);
}

#[test]
fn brackets_are_escaped_around_a_choice() {
    assert_eq!(written("[slow]a[/slow]", Place::Line), "[slow]a[/slow]");
    for place in [Place::Choice, Place::Echo] {
        assert_eq!(written("[slow]a[/slow]", place), r"\[slow\]a\[/slow\]");
    }
}

#[test]
fn whitespace_ink_drops_is_reported_where_it_is() {
    let losses = dialogue(" a  b   c\nd\te\rf", Place::Line, &mut Tags).losses;
    let places = losses.iter().map(|loss| loss.bytes.start);
    assert_eq!(places.collect::<Vec<_>>(), [0, 3, 6, 9, 11, 13]);
}

#[test]
fn strings_and_tags_keep_their_text() {
    assert_eq!(string("a \"b\" {c}"), r#""a \"b\" \{c\}""#);
    assert_eq!(
        tag("a", "b #c]", Place::Choice).as_deref(),
        Some(r"#a:b \#c\]")
    );
    assert_eq!(tag("a", "b\nc", Place::Line), None);
}

#[test]
fn large_numbers_are_split_for_inks_parser() {
    assert_eq!(float("-2"), "-2.0");
    assert_eq!(float("2.5"), "2.5");
    assert_eq!(float("-3000000000"), "-300000000.0 * 10.0");
    assert_eq!(
        float("9223372036854775807"),
        "922337203.0 * 1000000000.0 * 10.0"
    );
}
