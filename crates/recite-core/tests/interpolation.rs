use recite_core::{
    PlaceholderSyntaxKind, decode_interpolation_text, extract_placeholder_names,
    extract_placeholder_occurrences, rename_placeholders, validate_translation_placeholders,
};

#[test]
fn placeholder_validation_preserves_repetition() {
    assert!(validate_translation_placeholders("{name} {name}", "{name}").is_err());
    assert_eq!(
        extract_placeholder_occurrences(r"\{name\} {name}").unwrap(),
        ["name"]
    );
}

#[test]
fn interpolation_decodes_braces_and_preserves_bracket_backslashes() {
    for (source, decoded) in [
        (r"literal \{brace\}", "literal {brace}"),
        (r"\[sic\] [強調]é\[[/強調]", r"\[sic\] [強調]é\[[/強調]"),
        (r"two slashes \\[ stay", r"two slashes \\[ stay"),
    ] {
        assert_eq!(decode_interpolation_text(source), decoded);
    }
}

#[test]
fn literal_unicode_text_and_unrelated_escapes_stay_unchanged() {
    for source in [
        "Crème brûlée · 🦊\n[slow]À bientôt.[/slow]",
        r"A \path, \字, two \\slashes and a trailing \",
        "",
    ] {
        assert_eq!(decode_interpolation_text(source), source);
        assert!(extract_placeholder_names(source).unwrap().is_empty());
        let found = extract_placeholder_occurrences(source).unwrap();
        assert!(found.is_empty(), "{found:?}");
    }
}

#[test]
fn placeholder_scans_preserve_brace_errors_and_escaped_literals() {
    for (source, kind) in [
        ("À bientôt }", PlaceholderSyntaxKind::UnescapedClosingBrace),
        ("À bientôt {", PlaceholderSyntaxKind::Unterminated),
        (
            "À bientôt {Bad}",
            PlaceholderSyntaxKind::InvalidName("Bad".to_owned()),
        ),
    ] {
        assert_eq!(extract_placeholder_names(source).unwrap_err().kind(), &kind);
        assert_eq!(
            extract_placeholder_occurrences(source).unwrap_err().kind(),
            &kind,
        );
    }
    let source = r"À bientôt \{literal\} {name} {name}";
    assert_eq!(
        extract_placeholder_names(source)
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>(),
        ["name"],
    );
    assert_eq!(
        extract_placeholder_occurrences(source).unwrap(),
        ["name", "name"]
    );
    assert_eq!(
        decode_interpolation_text(source),
        "À bientôt {literal} {name} {name}"
    );
}

#[test]
fn placeholders_are_renamed_at_once_keeping_escapes_and_other_text() {
    let renames = [("name", "player"), ("player", "name"), ("count", "count")]
        .into_iter()
        .map(|(from, to)| (from.to_owned(), to.to_owned()))
        .collect();
    assert_eq!(
        rename_placeholders(r"{name} met {player} \{name\} 🦊 {name}.", &renames).unwrap(),
        r"{player} met {name} \{name\} 🦊 {player}."
    );
    assert!(matches!(
        rename_placeholders("{count} left", &renames).unwrap(),
        std::borrow::Cow::Borrowed(_)
    ));
    assert_eq!(
        rename_placeholders("{name", &renames).unwrap_err().kind(),
        &PlaceholderSyntaxKind::Unterminated
    );
}
