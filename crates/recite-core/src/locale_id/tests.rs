use super::LocaleId;

fn locale(value: &str) -> LocaleId {
    LocaleId::new(value).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn canonicalises_separator_case_and_whitespace() {
    for input in ["fr-CA", "fr_CA", "FR-ca", " fr_ca\n"] {
        assert_eq!(locale(input).as_str(), "fr-CA", "{input:?}");
    }
    assert_eq!(locale("zh-hant-tw").as_str(), "zh-Hant-TW");
    assert_eq!(locale("cy-x-cofi").as_str(), "cy-x-cofi");
}

#[test]
fn rejects_malformed_tags_with_the_original_value() {
    for input in ["", "   ", "-en", "fr--CA", "not a locale", "fr-CA-"] {
        let error = LocaleId::new(input).expect_err(input);
        assert_eq!(error.value(), input);
    }
}

#[test]
fn fallback_chain_truncates_to_well_formed_prefixes() {
    let chain = |value: &str| {
        locale(value)
            .fallback_chain()
            .iter()
            .map(LocaleId::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(chain("zh-Hant-TW"), ["zh-Hant-TW", "zh-Hant", "zh"]);
    assert_eq!(chain("cy-x-cofi"), ["cy-x-cofi", "cy"]);
    assert_eq!(chain("fr"), ["fr"]);
}
