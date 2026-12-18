use recite_core::Indent;
use recite_parser::{FormatError, LineChange, format_source};

fn formatted(source: &str) -> String {
    format_source("scene.recite", source, Indent::default())
        .unwrap_or_else(|error| panic!("{error:?}"))
        .text()
        .to_owned()
}

#[test]
fn nesting_is_reindented_two_spaces_a_level() {
    let source = [
        ":: start default",
        "    > speaker=mara @greeting",
        "         Hello.",
        "         ? @go",
        "              Go on.",
        "              -> END",
        "    :if ready()",
        "       -> next",
        "    :else",
        "       -> END",
        "",
        ":: next",
        ":match mood()",
        "    :case happy",
        "        -> END",
        "    :case sad",
        "        -> END",
        "",
    ]
    .join("\n");
    let expected = [
        ":: start default",
        "> speaker=mara @greeting",
        "  Hello.",
        "  ? @go",
        "    Go on.",
        "    -> END",
        ":if ready()",
        "  -> next",
        ":else",
        "  -> END",
        "",
        ":: next",
        ":match mood()",
        "  :case happy",
        "    -> END",
        "  :case sad",
        "    -> END",
        "",
    ]
    .join("\n");
    assert_eq!(formatted(&source), expected);
}

#[test]
fn nesting_follows_the_configured_indent() {
    let source = ":: start default\n> @a\n  Hi.\n  ? @go\n    Go.\n    -> END\n";
    let with = |indent| {
        format_source("scene.recite", source, indent)
            .expect("formats")
            .text()
            .to_owned()
    };
    assert_eq!(
        with(Indent::FourSpaces),
        ":: start default\n> @a\n    Hi.\n    ? @go\n        Go.\n        -> END\n"
    );
    assert_eq!(
        with(Indent::Tab),
        ":: start default\n> @a\n\tHi.\n\t? @go\n\t\tGo.\n\t\t-> END\n"
    );
}

#[test]
fn headers_get_single_spaces_but_quoted_values_calls_and_conditions_keep_theirs() {
    let source = concat!(
        "::  start   default\ttags=[dock,  \"night  watch\"]   \n",
        ">speaker=mara    @greeting  \n",
        "  Hello.\n",
        "!   immediate    play_sfx(\"relay\",   -4)  \n",
        ":if  ready()  and   seen(\"a  b\")  \n",
        "  ->   END\n",
        "#   A comment   keeps   its text.   \n",
        "->END\n",
    );
    let expected = concat!(
        ":: start default tags=[dock,  \"night  watch\"]\n",
        "> speaker=mara @greeting\n",
        "  Hello.\n",
        "! immediate play_sfx(\"relay\",   -4)\n",
        ":if ready()  and   seen(\"a  b\")\n",
        "  -> END\n",
        "#   A comment   keeps   its text.\n",
        "-> END\n",
    );
    assert_eq!(formatted(source), expected);
}

#[test]
fn prose_keeps_its_text_blank_lines_and_trailing_spaces() {
    let source = concat!(
        ":: start default\n",
        "> @greeting\n",
        "      First paragraph.  \n",
        "\n",
        "   \n",
        "      Second paragraph.\n",
        "> plural=count @plural\n",
        "      One {count} crate.\n",
        "      |    {count} crates.\n",
        "-> END\n",
    );
    let expected = concat!(
        ":: start default\n",
        "> @greeting\n",
        "  First paragraph.  \n",
        "\n",
        "\n",
        "  Second paragraph.\n",
        "> plural=count @plural\n",
        "  One {count} crate.\n",
        "  |    {count} crates.\n",
        "-> END\n",
    );
    assert_eq!(formatted(source), expected);
}

#[test]
fn blank_line_runs_collapse_and_the_file_ends_with_one_newline() {
    let source = "\n\n:: start default\n> @a\n  Hi.\n\n\n\n-> next\n\n\n:: next\n-> END";
    assert_eq!(
        formatted(source),
        ":: start default\n> @a\n  Hi.\n\n-> next\n\n:: next\n-> END\n"
    );
}

#[test]
fn a_comment_stays_in_the_body_its_indentation_puts_it_in() {
    let source = concat!(
        ":: start default\n",
        "? @go\n",
        "     Go.\n",
        "     # inside the choice\n",
        "     -> END\n",
        "# after the choice\n",
        "-> END\n",
    );
    let expected = concat!(
        ":: start default\n",
        "? @go\n",
        "  Go.\n",
        "  # inside the choice\n",
        "  -> END\n",
        "# after the choice\n",
        "-> END\n",
    );
    assert_eq!(formatted(source), expected);
}

#[test]
fn the_file_keeps_its_line_ending() {
    let source = ":: start default\r\n> @a\r\n    Hi.\r\n-> END\r\n";
    assert_eq!(
        formatted(source),
        ":: start default\r\n> @a\r\n  Hi.\r\n-> END\r\n"
    );
}

#[test]
fn a_stray_carriage_return_does_not_become_the_line_ending() {
    let source = "# note\r:: start default\n> @a\n    Hi.\n-> END\n";
    assert_eq!(
        formatted(source),
        "# note\n:: start default\n> @a\n  Hi.\n-> END\n"
    );
}

#[test]
fn mixed_line_endings_take_the_first_one() {
    let source = ":: start default\r\n> @a\n    Hi.\r\n-> END\n";
    assert_eq!(
        formatted(source),
        ":: start default\r\n> @a\r\n  Hi.\r\n-> END\r\n"
    );
}

#[test]
fn tabs_count_as_indentation_and_become_spaces() {
    let source = ":: start default\n\t> @a\n\t \tHi.\n\t-> END\n";
    assert_eq!(formatted(source), ":: start default\n> @a\n  Hi.\n-> END\n");
}

#[test]
fn comments_lose_trailing_whitespace_and_blank_lines_their_spaces() {
    let source = "# top \t\n:: start default\n   \n> @a\n  Hi.\n  # inside  \n-> END\n";
    assert_eq!(
        formatted(source),
        "# top\n:: start default\n\n> @a\n  Hi.\n  # inside\n-> END\n"
    );
}

#[test]
fn files_without_statements_format_to_their_comments() {
    assert_eq!(formatted(""), "");
    assert_eq!(formatted("\n  \n\n"), "");
    assert_eq!(formatted("  # one\n\n\n# two  \n"), "# one\n\n# two\n");
}

#[test]
fn changes_name_each_rewritten_or_removed_line() {
    let source = ":: start default\n> @a\n    Hi.\n\n\n-> END";
    let formatted = format_source("scene.recite", source, Indent::default()).expect("formats");
    assert_eq!(
        formatted.changes(),
        [
            LineChange {
                line: 2,
                replacement: Some("  Hi.\n".to_owned()),
            },
            LineChange {
                line: 4,
                replacement: None,
            },
            LineChange {
                line: 5,
                replacement: Some("-> END\n".to_owned()),
            },
        ]
    );
    let canonical =
        format_source("scene.recite", formatted.text(), Indent::default()).expect("formats");
    assert!(canonical.is_unchanged());
    assert_eq!(canonical.text(), formatted.text());
}

#[test]
fn a_file_with_errors_is_left_alone() {
    let source = ":: start default\n> @a\n    Hi.\n  -> END\n";
    let Err(FormatError::Malformed(diagnostics)) =
        format_source("scene.recite", source, Indent::default())
    else {
        panic!("a badly indented body must not be formatted");
    };
    let codes: Vec<&str> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(codes, ["RECITE_PARSE007"]);
}

#[test]
fn a_line_the_nesting_cannot_place_is_an_error_not_a_formatter_refusal() {
    let source = concat!(
        ":: start default\n",
        "> @a\n",
        "  Hello.\n",
        "  ? @c1\n",
        "    Yes.\n",
        "    -> END\n",
        " ? @c2\n",
        "   No.\n",
        "   -> END\n",
    );
    assert!(matches!(
        format_source("scene.recite", source, Indent::default()),
        Err(FormatError::Malformed(_))
    ));
}
