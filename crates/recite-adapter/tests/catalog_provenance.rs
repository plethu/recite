use recite_adapter::ReciteDialogueCatalog;
use recite_core::LocaleId;
use recite_runtime::localisation::{
    LocaleLookupAttempt, LocaleLookupOutcome, LocaleMatch, LocaleProvider, LocaleTranslation,
    TextDomain,
};

fn locale_id(value: &str) -> LocaleId {
    LocaleId::new(value).unwrap_or_else(|error| panic!("locale: {error}"))
}

fn locale() -> Result<LocaleId, Box<dyn std::error::Error>> {
    Ok(LocaleId::new("fr-CA")?)
}

#[test]
fn variant_fallback_precedes_exact_locale_base_and_lookup_agrees()
-> Result<(), Box<dyn std::error::Error>> {
    let mut catalog = ReciteDialogueCatalog::new();
    catalog.insert(&locale_id("fr-CA"), "line", "Source.", "Exact base.")?;
    catalog.insert_for_domain(
        &locale_id("fr-CA"),
        TextDomain::Line,
        "line",
        "Source.",
        "",
        Some("formal"),
    )?;
    catalog.insert_for_domain(
        &locale_id("fr"),
        TextDomain::Line,
        "line",
        "Source.",
        "Parent variant.",
        Some("formal"),
    )?;
    let locale = locale()?;
    let resolved = catalog.lookup_with_provenance(
        "line",
        "Source.",
        TextDomain::Line,
        &locale,
        Some("formal"),
    )?;
    assert_eq!(
        resolved.translation,
        Some(LocaleTranslation {
            template: "Parent variant.".to_owned(),
            matched: Some(LocaleMatch::new(locale_id("fr"), "line&formal", "line")),
        })
    );
    assert_eq!(
        resolved.attempts,
        vec![
            LocaleLookupAttempt::new(
                locale_id("fr-CA"),
                "line&formal",
                "line",
                LocaleLookupOutcome::MissingEntry,
            ),
            LocaleLookupAttempt::new(
                locale_id("fr"),
                "line&formal",
                "line",
                LocaleLookupOutcome::Matched,
            ),
        ]
    );
    assert_eq!(
        catalog.lookup("line", "Source.", TextDomain::Line, &locale, Some("formal"))?,
        resolved.into_template()
    );

    let base = catalog.lookup_with_provenance(
        "line",
        "Source.",
        TextDomain::Line,
        &locale,
        Some("informal"),
    )?;
    assert_eq!(base.template(), Some("Exact base."));
    assert_eq!(
        base.translation
            .as_ref()
            .and_then(|translation| translation.matched.as_ref())
            .map(|matched| matched.context.as_str()),
        Some("line")
    );
    assert_eq!(
        base.attempts
            .iter()
            .map(|attempt| attempt.outcome.clone())
            .collect::<Vec<_>>(),
        vec![
            LocaleLookupOutcome::MissingEntry,
            LocaleLookupOutcome::MissingEntry,
            LocaleLookupOutcome::Matched,
        ]
    );
    Ok(())
}

#[test]
fn every_singular_domain_reports_canonical_parent_match() -> Result<(), Box<dyn std::error::Error>>
{
    let mut catalog = ReciteDialogueCatalog::new();
    let cases = [
        (TextDomain::Line, "line", "line"),
        (TextDomain::Choice, "choice", "choice"),
        (
            TextDomain::AvailabilityReason,
            "blocked",
            "availability_reason:blocked",
        ),
        (
            TextDomain::PresentationLabel,
            "label",
            "presentation_label:label",
        ),
    ];
    for (domain, id, _) in cases {
        catalog.insert_for_domain(&locale_id("fr"), domain, id, "Source.", "Traduit.", None)?;
    }
    for (domain, id, context) in cases {
        let resolved = catalog.lookup_with_provenance(id, "Source.", domain, &locale()?, None)?;
        assert_eq!(
            resolved.translation,
            Some(LocaleTranslation {
                template: "Traduit.".to_owned(),
                matched: Some(LocaleMatch::new(locale_id("fr"), context, id)),
            })
        );
        assert_eq!(
            resolved.attempts,
            vec![
                LocaleLookupAttempt::new(
                    locale_id("fr-CA"),
                    context,
                    id,
                    LocaleLookupOutcome::MissingEntry
                ),
                LocaleLookupAttempt::new(
                    locale_id("fr"),
                    context,
                    id,
                    LocaleLookupOutcome::Matched
                ),
            ]
        );
    }
    Ok(())
}

#[test]
fn terminal_missing_lookup_keeps_attempts_without_inventing_a_match()
-> Result<(), Box<dyn std::error::Error>> {
    let catalog = ReciteDialogueCatalog::new();
    let locale = locale()?;
    let resolved = catalog.lookup_with_provenance(
        "missing",
        "Authored source.",
        TextDomain::Choice,
        &locale,
        Some("formal"),
    )?;
    assert_eq!(resolved.translation, None);
    assert_eq!(
        resolved.attempts,
        vec![
            LocaleLookupAttempt::new(
                locale_id("fr-CA"),
                "missing&formal",
                "missing",
                LocaleLookupOutcome::MissingEntry,
            ),
            LocaleLookupAttempt::new(
                locale_id("fr"),
                "missing&formal",
                "missing",
                LocaleLookupOutcome::MissingEntry,
            ),
            LocaleLookupAttempt::new(
                locale_id("fr-CA"),
                "missing",
                "missing",
                LocaleLookupOutcome::MissingEntry,
            ),
            LocaleLookupAttempt::new(
                locale_id("fr"),
                "missing",
                "missing",
                LocaleLookupOutcome::MissingEntry
            ),
        ]
    );
    assert_eq!(
        catalog.lookup(
            "missing",
            "Authored source.",
            TextDomain::Choice,
            &locale,
            Some("formal")
        )?,
        None
    );
    Ok(())
}
