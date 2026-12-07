use super::*;

const ENGLISH: &str = "nplurals=2; plural=(n != 1);";
const RUSSIAN: &str = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
const POLISH: &str =
    "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
const ARABIC: &str = "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5);";
/// gettext's Welsh rule, which sorts counts differently from CLDR's six Welsh categories.
const WELSH: &str = "nplurals=4; plural=(n==1) ? 0 : (n==2) ? 1 : (n != 8 && n != 11) ? 2 : 3;";

fn captions(rule: &str, language: Option<&str>) -> Vec<String> {
    let language = language.map(|language| LocaleId::new(language).unwrap());
    let forms = PluralRule::parse(rule).unwrap().forms();
    let guide = PluralGuide::prepare(Some(rule), forms, language.as_ref());
    (0..forms).map(|form| guide.form_caption(form)).collect()
}

#[test]
fn a_rule_that_agrees_with_cldr_names_its_forms_and_shows_their_exceptions() {
    assert_eq!(
        captions(RUSSIAN, Some("ru")),
        [
            "One · 1, 21, 31, …",
            "Few · 2–4, 22–24, 32–34, …",
            "Many · 0, 5–20, 25–30, …",
        ]
    );
    assert_eq!(
        captions(POLISH, Some("pl")),
        [
            "One · 1",
            "Few · 2–4, 22–24, 32–34, …",
            "Many · 0, 5–21, 25–31, …"
        ]
    );
    assert_eq!(
        captions(ARABIC, Some("ar")),
        [
            "Zero · 0",
            "One · 1",
            "Two · 2",
            "Few · 3–10, 103–110, 203–210, …",
            "Many · 11–99, 111–199, 211–299, …",
            "Other · 100–102, 200–202, 300–302, …",
        ]
    );
    // Japanese has one form, so its only field reads as a singular translation.
    assert_eq!(
        captions("nplurals=1; plural=0;", Some("ja")),
        ["Translation"]
    );
    assert_eq!(
        captions(ENGLISH, Some("en-GB")),
        ["One · 1", "Other · 0, 2, 3, 4, …"]
    );
}

#[test]
fn a_rule_that_disagrees_with_cldr_or_has_no_language_numbers_its_forms() {
    assert_eq!(
        captions(WELSH, Some("cy")),
        [
            "Form 1 · 1",
            "Form 2 · 2",
            "Form 3 · 0, 3–7, 9, 10, …",
            "Form 4 · 8, 11"
        ]
    );
    assert_eq!(
        captions(ENGLISH, Some("fr")),
        ["Form 1 · 1", "Form 2 · 0, 2, 3, 4, …"],
        "French puts 0 with 1"
    );
    assert_eq!(
        captions(ENGLISH, None),
        ["Form 1 · 1", "Form 2 · 0, 2, 3, 4, …"]
    );
}

#[test]
fn the_field_name_reads_the_caption_without_an_ellipsis() {
    let russian = LocaleId::new("ru").unwrap();
    let guide = PluralGuide::prepare(Some(RUSSIAN), 3, Some(&russian));
    assert_eq!(
        guide.field_name(2),
        "Translation, Many: 0, 5 to 20, 25 to 30 and more"
    );
    let invalid = PluralGuide::prepare(Some(RUSSIAN), 2, Some(&russian));
    assert!(!invalid.valid());
    assert_eq!(invalid.form_caption(1), "Form 2");
    assert_eq!(invalid.field_name(1), "Translation, Form 2");
}

#[test]
fn a_form_found_only_among_millions_keeps_cldr_names_and_an_unreached_form_shows_none() {
    // The CLDR-aligned French rule gives millions their own form.
    let french = "nplurals=3; plural=(n == 0 || n == 1) ? 0 : n != 0 && n % 1000000 == 0 ? 1 : 2;";
    assert_eq!(
        captions(french, Some("fr")),
        [
            "One · 0, 1",
            "Many · 1000000, 2000000, …",
            "Other · 2, 3, 4, …"
        ]
    );
    // The classic French rule keeps its two names, though CLDR puts millions in "many".
    assert_eq!(
        captions("nplurals=2; plural=(n > 1);", Some("fr")),
        ["One · 0, 1", "Other · 2, 3, 4, …"]
    );
    let unreached = "nplurals=3; plural=(n == 0 ? 0 : 1);";
    assert_eq!(
        captions(unreached, Some("en")),
        ["Form 1 · 0", "Form 2 · 1, 2, 3, …", "Form 3"]
    );
    let guide = PluralGuide::prepare(Some(unreached), 3, None);
    assert_eq!(guide.field_name(2), "Translation, Form 3");
}

#[test]
fn a_script_subtag_keeps_its_language_s_rules() {
    let serbian = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
    assert_eq!(
        captions(serbian, Some("sr-Latn")),
        captions(serbian, Some("sr"))
    );
    assert!(captions(serbian, Some("sr-Latn"))[0].starts_with("One · "));
}
