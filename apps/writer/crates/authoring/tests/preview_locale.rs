use recite_compiler::authoring::{CatalogInput, CatalogResolutionPolicy};
use recite_core::{LocaleId, ScalarValue, po::PoDocument};
use recite_writer_model::{Document, Preview, PreviewSetup};

#[test]
fn trial_uses_fixed_plural_values_and_records_variant_locale_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    let document = Document::new(
        ":: start default\n> bind=(count:int=$tickets) @w3xnt5r\n  {count} ticket\n  | {count} tickets\n-> END\n",
    )?;
    assert_eq!(document.preview_bindings()[0].value, "tickets");
    let po = PoDocument::parse(
        "msgid \"\"\nmsgstr \"Language: fr\\nPlural-Forms: nplurals=2; plural=(n > 1);\\n\"\n\nmsgctxt \"w3xnt5r\"\nmsgid \"{count} ticket\"\nmsgid_plural \"{count} tickets\"\nmsgstr[0] \"{count} billet\"\nmsgstr[1] \"{count} billets\"\n",
    )?;
    let mut setup = PreviewSetup {
        policy: CatalogResolutionPolicy::new(Some(LocaleId::new("fr-CA")?))
            .with_variant("formal")?,
        catalogues: vec![CatalogInput::from_document(LocaleId::new("fr")?, po)?],
        ..PreviewSetup::default()
    };
    setup
        .values
        .insert("tickets".into(), ScalarValue::Integer(2));
    let mut preview = Preview::configured(&document, None, setup.clone())?;
    setup
        .values
        .insert("tickets".into(), ScalarValue::Integer(1));
    assert_eq!(preview.advance(None)?.text, "2 billets");
    let trace = preview
        .trace()
        .plural_line("w3xnt5r")
        .ok_or("plural trace")?;
    let matched = trace.resolution.matched().ok_or("plural match")?;
    assert_eq!(matched.locale, "fr");
    assert_eq!(matched.context, "w3xnt5r");
    assert_eq!(trace.selected_arm, 1);
    let attempts = &trace.resolution.attempts;
    assert_eq!(attempts.len(), 4);
    use recite_runtime::localisation::PluralResolutionOutcome;
    for attempt in &attempts[..3] {
        assert_eq!(attempt.outcome, PluralResolutionOutcome::MissingEntry);
    }
    let missing_variant = attempts[..3]
        .iter()
        .find(|a| a.locale == "fr")
        .ok_or("French variant attempt")?;
    assert_eq!(missing_variant.selected_arm, Some(1));
    assert_eq!(attempts[3].outcome, PluralResolutionOutcome::Matched);
    let mut next = Preview::configured(&document, None, setup)?;
    assert_eq!(next.advance(None)?.text, "1 billet");
    Ok(())
}
