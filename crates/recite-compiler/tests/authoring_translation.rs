//! Which blocks are reported as needing translation, and for whom.
use std::fmt::Write as _;

use recite_compiler::authoring::{TranslationCatalog, untranslated_blocks};
use recite_core::po::{PoDocument, PoStatusIndex};

const SOURCE: &str = "\
:: start default speaker=guard
> @halt
  Halt!
  ? @bribe
    Offer a coin.
    -> END

:: gate
> @pass
  You may pass.
-> END
";

fn catalog(language: &str, entries: &[(&str, &str, &str)]) -> TranslationCatalog {
    let mut source = format!("msgid \"\"\nmsgstr \"\"\n\"Language: {language}\\n\"\n");
    for (context, text, translation) in entries {
        let _ = write!(
            source,
            "\nmsgctxt \"{context}\"\nmsgid \"{text}\"\nmsgstr \"{translation}\"\n"
        );
    }
    let document = PoDocument::parse(source).expect("catalogue parses");
    TranslationCatalog::new(
        "locale/file.po",
        PoStatusIndex::new(document).expect("contexts are unique"),
    )
}

#[test]
fn each_block_reports_its_untranslated_and_outdated_text_once() {
    let french = catalog(
        "fr",
        &[
            ("halt", "Halt!", "Halte !"),
            ("bribe", "Offer a bribe.", "Offrir un pot-de-vin."),
            ("pass", "You may pass.", "Passez."),
        ],
    );
    let german = catalog("de", &[("pass", "You may pass.", "Ihr dürft passieren.")]);

    let findings = untranslated_blocks("gate.recite", SOURCE, &[french, german]);

    let [start] = &findings[..] else {
        panic!("only `start` needs translating: {findings:?}");
    };
    assert_eq!(start.code.as_str(), "RECITE_TRANSLATION001");
    assert_eq!(start.span.start.line(), 1);
    assert_eq!(
        start.message,
        "2 line(s) or choice(s) in block `start` need translating: de, fr"
    );
    let lines = start
        .related_presentations
        .iter()
        .map(|related| related.span.start.line())
        .collect::<Vec<_>>();
    assert_eq!(lines, [3, 5]);
}

#[test]
fn a_translation_waiting_for_review_is_left_to_its_translator() {
    let mut document =
        PoDocument::parse("msgctxt \"pass\"\nmsgid \"You may pass.\"\nmsgstr \"Passez.\"\n")
            .expect("catalogue parses");
    let id = document.entries()[0].id();
    document.set_fuzzy(id, true).expect("entry exists");
    let catalog = TranslationCatalog::new(
        "locale/fr.po",
        PoStatusIndex::new(document).expect("contexts are unique"),
    );
    let gate = &SOURCE[SOURCE.find(":: gate").expect("gate block")..];
    assert_eq!(untranslated_blocks("gate.recite", gate, &[catalog]), []);
}

#[test]
fn a_catalogue_without_a_language_is_named_by_its_file() {
    let findings = untranslated_blocks("gate.recite", SOURCE, &[catalog("", &[])]);
    assert_eq!(findings.len(), 2);
    assert!(findings[1].message.ends_with(": locale/file.po"));
}
