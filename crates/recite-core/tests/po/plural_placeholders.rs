use recite_core::po::{PoDiagnosticKind, PoDocument, PoParseError};

const ENGLISH: &str = "nplurals=2; plural=(n != 1);";
const JAPANESE: &str = "nplurals=1; plural=0;";
const RUSSIAN: &str = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : \
     n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
const ARABIC: &str = "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : \
     n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5);";

/// Translates "One loaf." and "{n} loaves." with a text for each form.
fn translate(rule: &str, texts: &[&str]) -> Result<PoDocument, PoParseError> {
    let texts = texts.iter().enumerate();
    let texts = texts.map(|(arm, text)| format!("msgstr[{arm}] \"{text}\"\n"));
    PoDocument::parse(format!(
        "msgid \"\"\nmsgstr \"\"\n\"Plural-Forms: {rule}\\n\"\n\n\
         msgctxt \"loaves\"\nmsgid \"One loaf.\"\nmsgid_plural \"{{n}} loaves.\"\n{}",
        texts.collect::<String>()
    ))
}

fn refusal(rule: &str, texts: &[&str]) -> String {
    let error = translate(rule, texts).expect_err("refused");
    let PoDiagnosticKind::PlaceholderMismatch(detail) = error.kind() else {
        panic!("{error:?}");
    };
    detail.clone()
}

#[test]
fn a_form_for_several_counts_can_show_the_count() {
    translate(JAPANESE, &["パン{n}個。"]).expect("Japanese");
    translate(RUSSIAN, &["{n} хлеб.", "{n} хлеба.", "{n} хлебов."]).expect("Russian");
    translate(ENGLISH, &["{n} loaf.", "{n} loaves."]).expect("English");
}

#[test]
fn a_form_for_one_count_can_leave_it_out() {
    let texts = [
        "{n} خبز.",
        "خبز واحد.",
        "خبزان.",
        "{n} أخباز.",
        "{n} خبزا.",
        "{n} خبز.",
    ];
    translate(ARABIC, &texts).expect("Arabic");
}

#[test]
fn a_later_form_for_several_counts_shows_the_count() {
    let detail = refusal(RUSSIAN, &["{n} хлеб.", "хлеба.", "{n} хлебов."]);
    assert!(detail.contains("missing {n}"), "{detail}");
    let detail = refusal(ENGLISH, &["One loaf.", "Loaves."]);
    assert!(detail.contains("missing {n}"), "{detail}");
}

#[test]
fn no_form_can_show_other_placeholders() {
    let detail = refusal(ENGLISH, &["{who} loaf.", "{n} loaves."]);
    assert!(detail.contains("extra {who}"), "{detail}");
    assert!(!detail.contains("{n}"), "{detail}");
}
