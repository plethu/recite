use super::*;

#[test]
fn each_text_is_for_one_of_the_language_s_categories() {
    for (language, categories) in [
        ("ja", &["other"][..]),
        ("zh-Hans", &["other"]),
        ("ko", &["other"]),
        ("de", &["one", "other"]),
        ("fr", &["one", "other"]),
        ("pt-BR", &["one", "other"]),
        ("pt-PT", &["one", "other"]),
        ("ru", &["one", "few", "many"]),
        ("uk", &["one", "few", "many"]),
        ("sr-Latn", &["one", "few", "other"]),
        ("pl", &["one", "few", "many"]),
        ("cs", &["one", "few", "other"]),
        ("ar", &["zero", "one", "two", "few", "many", "other"]),
        ("cy", &["zero", "one", "two", "few", "many", "other"]),
    ] {
        let forms = Forms::of(language).unwrap_or_else(|| panic!("{language}"));
        assert_eq!(forms.categories, categories, "{language}");
    }
}

#[test]
fn most_languages_have_a_header() {
    let known = "af ar az be bg bn bs ca cs cy da de el en es et eu fa fi fil fr ga gl he hi hr hu \
                 hy id is it ja ka kk km ko lt lv mk mn ms mt nb nl pl pt ro ru sk sl sq sr sv sw \
                 ta te th tr uk ur uz vi zh";
    for language in known.split_whitespace() {
        assert!(Forms::of(language).is_some(), "{language}");
    }
    assert_eq!(Forms::of("not a language"), None);
}

#[test]
fn every_header_is_needed() {
    let used = ('a'..='z')
        .flat_map(|first| ('a'..='z').map(move |second| format!("{first}{second}")))
        .chain(["fil".to_owned()])
        .filter_map(|language| Some(Forms::of(&language)?.header))
        .collect::<Vec<_>>();
    for header in HEADERS {
        assert!(used.contains(&header), "{header}");
    }
}
