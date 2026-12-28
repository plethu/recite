use recite_adapter::{AdapterErrorKind, ReciteDialogueCatalog};
use recite_core::LocaleId;
use recite_runtime::localisation::{LocaleProvider, TextDomain};

fn locale(value: &str) -> Result<LocaleId, Box<dyn std::error::Error>> {
    Ok(LocaleId::new(value)?)
}

#[test]
fn singular_keys_and_queries_share_canonical_locale_and_valid_parent_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = ReciteDialogueCatalog::new();
    catalog.insert(&locale("fr-fr")?, "line", "Hello.", "Bonjour.")?;
    catalog.insert(&locale("fr")?, "parent", "Parent.", "Français.")?;

    assert_eq!(
        catalog.lookup("line", "Hello.", TextDomain::Line, &locale("fr-FR")?, None)?,
        Some("Bonjour.".to_owned())
    );
    assert_eq!(
        catalog.lookup(
            "parent",
            "Parent.",
            TextDomain::Line,
            &locale("fr-FR")?,
            None,
        )?,
        Some("Français.".to_owned())
    );
    let conflict = catalog.insert(&locale("fr-FR")?, "line", "Hello.", "Salut.");
    assert_eq!(
        conflict.err().map(|error| error.kind()),
        Some(AdapterErrorKind::Localisation)
    );
    Ok(())
}

#[test]
fn plural_rule_entries_and_provenance_use_canonical_locale()
-> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = ReciteDialogueCatalog::new();
    catalog.set_plural_forms(&locale("fr-fr")?, "nplurals=2; plural=(n != 1);")?;
    catalog.insert_plural(
        &locale("fr-FR")?,
        "letters",
        "One letter.",
        "Many letters.",
        vec!["Une lettre.".to_owned(), "Des lettres.".to_owned()],
        None,
    )?;
    let resolved = catalog.resolve_plural(
        "letters",
        "One letter.",
        "Many letters.",
        2,
        TextDomain::Line,
        &locale("fr-fr")?,
        None,
    )?;
    assert_eq!(
        resolved
            .translation
            .as_ref()
            .map(|translation| translation.template.as_str()),
        Some("Des lettres.")
    );
    assert_eq!(
        resolved.matched().map(|matched| matched.locale.as_str()),
        Some("fr-FR")
    );
    Ok(())
}

#[test]
fn a_plural_form_for_several_counts_can_show_the_count() -> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = ReciteDialogueCatalog::new();
    let japanese = locale("ja")?;
    catalog.set_plural_forms(&japanese, "nplurals=1; plural=0;")?;
    let mut insert = |id, text: &str| {
        let texts = vec![text.to_owned()];
        catalog.insert_plural(&japanese, id, "One loaf.", "{n} loaves.", texts, None)
    };
    insert("loaves", "パン{n}個。")?;
    let refused = insert("rolls", "パン{who}個。");
    assert_eq!(
        refused.err().map(|error| error.kind()),
        Some(AdapterErrorKind::Localisation)
    );
    Ok(())
}

#[test]
fn po_import_canonicalizes_locale() -> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = ReciteDialogueCatalog::new();
    let po = "msgctxt \"w3xnt5r\"\nmsgid \"Hello.\"\nmsgstr \"Bonjour.\"\n";
    catalog.import_po(&locale("fr-fr")?, "dialogue.po", po)?;
    assert_eq!(
        catalog.lookup(
            "w3xnt5r",
            "Hello.",
            TextDomain::Line,
            &locale("fr-FR")?,
            None
        )?,
        Some("Bonjour.".to_owned())
    );
    Ok(())
}
