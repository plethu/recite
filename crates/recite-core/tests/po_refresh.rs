use recite_core::po::{PoDocument, PoEdit, PoRefreshError};

#[test]
fn refresh_preserves_translations_notes_unknown_fields_and_marks_source_changes() {
    let original = PoDocument::parse(concat!(
        "msgid \"\"\nmsgstr \"Language: fr\\n\"\n\n",
        "# Translator's note\n#. block: old\n#, custom\nmsgctxt \"ffee6p8\"\nmsgid \"Hello\"\nmsgstr \"Bonjour\"\nextra \"vendor\"\n\n",
        "msgctxt \"rthh7ab\"\nmsgid \"G11111111111111111111\"\nmsgstr \"Parti\"\n"
    )).unwrap();
    let template = PoDocument::parse(concat!(
        "#. block: new\nmsgctxt \"ffee6p8\"\nmsgid \"Hello {name}\"\nmsgstr \"\"\n\n",
        "msgctxt \"bqyvpqq\"\nmsgid \"New\"\nmsgstr \"\"\n"
    ))
    .unwrap();
    let refreshed = original.refreshed(&template).unwrap();
    let changed = refreshed
        .entries()
        .iter()
        .find(|e| e.context() == Some("ffee6p8"))
        .unwrap();
    assert_eq!(changed.translation(), Some("Bonjour"));
    assert_eq!(changed.source_text(), "Hello {name}");
    assert!(changed.flags().iter().any(|f| f == "fuzzy"));
    assert!(refreshed.source().contains("# Translator's note"));
    assert!(refreshed.source().contains("extra \"vendor\""));
    assert!(refreshed.source().contains("#. block: new"));
    assert!(!refreshed.source().contains("#. block: old"));
    assert!(
        refreshed
            .entries()
            .iter()
            .any(|e| e.context() == Some("rthh7ab")
                && e.is_obsolete()
                && e.translation() == Some("Parti"))
    );
    assert_eq!(
        refreshed.find("bqyvpqq", "New").unwrap().translation(),
        Some("")
    );
    assert_eq!(
        refreshed.refreshed(&template).unwrap().source(),
        refreshed.source()
    );
    assert_eq!(
        original.find("ffee6p8", "Hello").unwrap().translation(),
        Some("Bonjour")
    );
}

#[test]
fn variants_follow_their_base_and_do_not_replace_the_default_entry() {
    let original =
        PoDocument::parse("msgctxt \"ffee6p8&formal\"\nmsgid \"Hi\"\nmsgstr \"Hello\"\n").unwrap();
    let template = PoDocument::parse("msgctxt \"ffee6p8\"\nmsgid \"Hey\"\nmsgstr \"\"\n").unwrap();
    let result = original.refreshed(&template).unwrap();
    assert_eq!(result.entries().len(), 2);
    assert_eq!(result.entries()[0].context(), Some("ffee6p8&formal"));
    assert_eq!(result.entries()[0].translation(), Some("Hello"));
    assert_eq!(
        result.find("ffee6p8", "Hey").unwrap().translation(),
        Some("")
    );
}

#[test]
fn ambiguous_contexts_are_refused_without_mutation() {
    let original = PoDocument::parse("msgctxt \"ffee6p8\"\nmsgid \"Hi\"\nmsgstr \"\"\n\nmsgctxt \"ffee6p8\"\nmsgid \"Hey\"\nmsgstr \"\"\n").unwrap();
    assert!(matches!(
        original.refreshed(&original),
        Err(PoRefreshError::AmbiguousContext(_))
    ));
}

#[test]
fn new_plurals_use_target_arm_count_and_shape_changes_are_explicit() {
    let original = PoDocument::parse(
        "msgid \"\"\nmsgstr \"Plural-Forms: nplurals=3; plural=n == 1 ? 0 : n == 2 ? 1 : 2;\\n\"\n",
    )
    .unwrap();
    let template = PoDocument::parse("msgctxt \"ffee6p8\"\nmsgid \"One\"\nmsgid_plural \"Many\"\nmsgstr[0] \"\"\nmsgstr[1] \"\"\n").unwrap();
    let refreshed = original.refreshed(&template).unwrap();
    assert_eq!(refreshed.entries()[1].plural_translations().len(), 3);
    let singular = PoDocument::parse("msgctxt \"ffee6p8\"\nmsgid \"One\"\nmsgstr \"\"\n").unwrap();
    assert!(matches!(
        singular.refreshed(&template),
        Err(PoRefreshError::PluralShape(_))
    ));
    assert!(matches!(
        PoDocument::parse("").unwrap().refreshed(&template),
        Err(PoRefreshError::MissingPluralRule)
    ));
}

#[test]
fn refresh_preserves_crlf_and_existing_obsolete_records() {
    let text = "# note\r\nmsgctxt \"ffee6p8\"\r\nmsgid \"Hello\"\r\nmsgstr \"Bonjour\"\r\n\r\n#~ msgctxt \"rthh7ab\"\r\n#~ msgid \"Old\"\r\n#~ msgstr \"Vieux\"\r\n";
    let original = PoDocument::parse(text).unwrap();
    let template =
        PoDocument::parse("msgctxt \"ffee6p8\"\nmsgid \"Hello\"\nmsgstr \"\"\n").unwrap();
    assert_eq!(original.refreshed(&template).unwrap().source(), text);
}

#[test]
fn unchanged_refresh_matches_reparse_and_returns_independent_editable_records() {
    let text = concat!(
        "msgid \"\"\nmsgstr \"Language: fr\\nPlural-Forms: nplurals=2; plural=n > 1;\\n\"\n\n",
        "#. block: été\n#: dialogue/été.recite:4:2\n# Translator's note\n#, custom\n",
        "msgctxt \"ffee6p8\"\nmsgid \"Été\"\nmsgstr \"Summer\"\nextra \"vendor\"\n\n",
        "msgctxt \"rthh7ab\"\nmsgid \"One\"\nmsgid_plural \"Many\"\nmsgstr[0] \"Un\"\nmsgstr[1] \"Plusieurs\"\n\n",
        "#~ msgctxt \"bqyvpqq\"\n#~ msgid \"Old\"\n#~ msgstr \"Vieux\"\n",
    );
    for ending in ["\n", "\r\n"] {
        let source = text.replace('\n', ending);
        let original = PoDocument::parse_with_path("locale/fr.po", &source).unwrap();
        let mut refreshed = original.refreshed(&original).unwrap();
        let reparsed = PoDocument::parse_with_path("locale/fr.po", &source).unwrap();
        assert_eq!(refreshed, reparsed);
        assert_eq!(refreshed, original);
        let singular = refreshed.find("ffee6p8", "Été").unwrap().id();
        let plural = refreshed.find("rthh7ab", "One").unwrap().id();
        refreshed
            .apply_edits([
                PoEdit::translation(singular, "Été traduit"),
                PoEdit::plural_translation(plural, 1, "Beaucoup"),
            ])
            .unwrap();
        assert_eq!(original.source(), source);
        assert_eq!(original, reparsed);
        assert_eq!(
            refreshed.entry(singular).unwrap().translation(),
            Some("Été traduit")
        );
        assert_eq!(
            refreshed.entry(plural).unwrap().plural_translations()[1].text(),
            "Beaucoup"
        );
        assert_eq!(
            refreshed,
            PoDocument::parse_with_path("locale/fr.po", refreshed.source()).unwrap()
        );
    }
}

#[test]
fn refreshing_the_same_template_still_normalizes_extractor_comments() {
    let original = PoDocument::parse(concat!(
        "# Translator's note\n#. block: été\n#: dialogue/été.recite:4:2\n",
        "msgctxt \"ffee6p8\"\nmsgid \"Été\"\nmsgstr \"Summer\"\n",
    ))
    .unwrap();
    let refreshed = original.refreshed(&original).unwrap();
    assert_eq!(
        refreshed.source(),
        concat!(
            "#. block: été\n#: dialogue/été.recite:4:2\n# Translator's note\n",
            "msgctxt \"ffee6p8\"\nmsgid \"Été\"\nmsgstr \"Summer\"\n",
        )
    );
    assert_ne!(refreshed, original);
    assert_eq!(refreshed.refreshed(&original).unwrap(), refreshed);
}

#[test]
fn appended_entries_follow_one_blank_line_whether_or_not_the_catalogue_ends_in_a_newline() {
    let template = PoDocument::parse("msgctxt \"bqyvpqq\"\nmsgid \"New\"\nmsgstr \"\"\n").unwrap();
    for original in [
        "msgctxt \"ffee6p8\"\nmsgid \"Hello\"\nmsgstr \"Bonjour\"\n",
        "msgctxt \"ffee6p8\"\nmsgid \"Hello\"\nmsgstr \"Bonjour\"",
    ] {
        let refreshed = PoDocument::parse(original)
            .unwrap()
            .refreshed(&template)
            .unwrap();
        assert!(
            refreshed
                .source()
                .contains("msgstr \"Bonjour\"\n\nmsgctxt \"bqyvpqq\""),
            "{:?}",
            refreshed.source()
        );
    }
}

#[test]
fn refresh_keeping_leaves_kept_records_and_skips_kept_new_entries() {
    let original = PoDocument::parse(concat!(
        "msgctxt \"ffee6p8\"\nmsgid \"Hello\"\nmsgstr \"Bonjour\"\n\n",
        "msgctxt \"rthh7ab\"\nmsgid \"Gone\"\nmsgstr \"Parti\"\n"
    ))
    .unwrap();
    let template = PoDocument::parse(concat!(
        "msgctxt \"ffee6p8\"\nmsgid \"Hello {name}\"\nmsgstr \"\"\n\n",
        "msgctxt \"bqyvpqq\"\nmsgid \"New\"\nmsgstr \"\"\n"
    ))
    .unwrap();
    let kept = ["ffee6p8", "rthh7ab", "bqyvpqq"]
        .map(String::from)
        .into_iter()
        .collect();
    let refreshed = original.refreshed_keeping(&template, &kept).unwrap();
    assert_eq!(refreshed.source(), original.source());
    let kept = std::iter::once("ffee6p8".to_owned()).collect();
    let refreshed = original.refreshed_keeping(&template, &kept).unwrap();
    let hello = refreshed.find("ffee6p8", "Hello").unwrap();
    assert_eq!(hello.translation(), Some("Bonjour"));
    let found = hello.flags();
    assert!(found.is_empty(), "{found:?}");
    assert!(refreshed.find("bqyvpqq", "New").is_some());
    assert!(
        refreshed
            .entries()
            .iter()
            .any(|e| e.context() == Some("rthh7ab") && e.is_obsolete())
    );
}

#[test]
fn a_restricted_refresh_matches_the_full_refresh_for_the_contexts_kept() {
    let catalogue = PoDocument::parse(concat!(
        "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n\"Plural-Forms: nplurals=2; plural=(n > 1);\\n\"\n\n",
        "msgctxt \"same\"\nmsgid \"Same\"\nmsgstr \"Pareil\"\n\n",
        "# Translator's note\nmsgctxt \"reworded\"\nmsgid \"Old\"\nmsgstr \"Ancien\"\n\n",
        "msgctxt \"reworded&formal\"\nmsgid \"Old\"\nmsgstr \"Ancien, monsieur\"\n\n",
        "#, fuzzy\nmsgctxt \"unsure\"\nmsgid \"Unsure\"\nmsgstr \"Incertain\"\n\n",
        "msgctxt \"gone\"\nmsgid \"Gone\"\nmsgstr \"Parti\"\n\n",
        "#~ msgctxt \"older\"\n#~ msgid \"Older\"\n#~ msgstr \"Plus vieux\"\n",
    ))
    .unwrap();
    let template = PoDocument::parse(concat!(
        "msgctxt \"same\"\nmsgid \"Same\"\nmsgstr \"\"\n\n",
        "msgctxt \"reworded\"\nmsgid \"New\"\nmsgstr \"\"\n\n",
        "msgctxt \"unsure\"\nmsgid \"Unsure\"\nmsgstr \"\"\n\n",
        "msgctxt \"added\"\nmsgid \"Added\"\nmsgstr \"\"\n\n",
        "msgctxt \"count\"\nmsgid \"One\"\nmsgid_plural \"Many\"\nmsgstr[0] \"\"\n",
    ))
    .unwrap();
    let wanted = ["reworded", "unsure", "gone", "added", "count"]
        .into_iter()
        .collect();
    let full = catalogue.refreshed(&template).unwrap();
    let restricted = catalogue
        .restricted_to(&wanted)
        .unwrap()
        .refreshed(&template.restricted_to(&wanted).unwrap())
        .unwrap();
    let summary = |document: &PoDocument| {
        document
            .entries()
            .iter()
            .filter(|entry| !entry.is_header())
            .filter_map(|entry| {
                let context = entry.context()?;
                let base = context.split_once('&').map_or(context, |(base, _)| base);
                wanted.contains(base).then(|| {
                    (
                        context.to_owned(),
                        entry.is_obsolete(),
                        entry.review_state(),
                        entry.source_text().to_owned(),
                        entry.translation().map(str::to_owned),
                    )
                })
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(summary(&restricted), summary(&full));
    assert_eq!(summary(&full).len(), 6);
    assert!(matches!(
        PoDocument::parse(
            "msgctxt \"a\"\nmsgid \"A\"\nmsgstr \"\"\n\nmsgctxt \"a\"\nmsgid \"B\"\nmsgstr \"\"\n"
        )
        .unwrap()
        .restricted_to(&wanted),
        Err(PoRefreshError::AmbiguousContext(_))
    ));
}
