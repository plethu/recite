use super::{OpenArgument, OpenCall, open_argument};

fn name(function: &str, by_position: usize, named: &[&str], assigned: bool) -> OpenArgument {
    OpenArgument::Name(OpenCall {
        function: function.to_owned(),
        by_position,
        named: named.iter().map(|name| (*name).to_owned()).collect(),
        assigned,
    })
}

#[test]
fn finds_the_innermost_open_call() {
    for (before, expected) in [
        ("has(", name("has", 0, &[], false)),
        ("has (bay, ", name("has", 1, &[], false)),
        (
            "ready() and (has(bay, count=2, i",
            name("has", 1, &["count"], false),
        ),
        (r#"say("a, \"b\" (c=", t"#, name("say", 1, &[], false)),
        ("चाबी_है(वस्तु=a, हिन्दी", name("चाबी_है", 0, &["वस्तु"], false)),
    ] {
        assert_eq!(open_argument(before, ""), Some(expected), "{before}");
    }
}

#[test]
fn grouping_parentheses_and_closed_calls_open_nothing() {
    for before in ["", "ready", "(", "not (", "ready() and (", "has(bay)"] {
        assert_eq!(open_argument(before, ")"), None, "{before}");
    }
}

#[test]
fn values_take_no_name() {
    for before in ["move(to=", "move(to = b", r#"move("to"#, r#"move("to""#] {
        assert_eq!(
            open_argument(before, ")"),
            Some(OpenArgument::Value),
            "{before}"
        );
    }
}

#[test]
fn arguments_after_the_cursor_count_too() {
    assert_eq!(
        open_argument("near(", "from=1, to=\")\") and far(x=1)"),
        Some(name("near", 0, &["to"], true))
    );
    assert_eq!(
        open_argument("near(fr", ", to=2)"),
        Some(name("near", 0, &["to"], false))
    );
}
