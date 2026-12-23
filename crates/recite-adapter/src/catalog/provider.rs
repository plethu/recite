use recite_core::LocaleId;
use recite_core::po::{PluralArm, evaluate_plural_form};
use recite_runtime::localisation::{
    LocaleError, LocaleLookupAttempt, LocaleLookupOutcome, LocaleLookupProvenance, LocaleMatch,
    LocaleProvider, PluralResolution, PluralResolutionAttempt, PluralResolutionOutcome,
    PluralTranslation, TextDomain,
};

use super::{CatalogKey, ReciteDialogueCatalog, contexts, gettext_context};

impl LocaleProvider for ReciteDialogueCatalog {
    fn lookup(
        &self,
        id: &str,
        source_text: &str,
        domain: TextDomain,
        locale: &LocaleId,
        variant: Option<&str>,
    ) -> Result<Option<String>, LocaleError> {
        self.lookup_with_provenance(id, source_text, domain, locale, variant)
            .map(LocaleLookupProvenance::into_template)
    }

    fn lookup_with_provenance(
        &self,
        id: &str,
        source_text: &str,
        domain: TextDomain,
        locale: &LocaleId,
        variant: Option<&str>,
    ) -> Result<LocaleLookupProvenance, LocaleError> {
        let context = gettext_context(id, domain);
        let fallbacks = locale.fallback_chain();
        let mut attempts = Vec::new();
        for candidate_context in contexts(&context, variant) {
            for candidate_locale in &fallbacks {
                if let Some(text) =
                    self.lookup_context_for(candidate_locale, &candidate_context, source_text)
                {
                    attempts.push(LocaleLookupAttempt::new(
                        candidate_locale.clone(),
                        &candidate_context,
                        id,
                        LocaleLookupOutcome::Matched,
                    ));
                    return Ok(LocaleLookupProvenance::translated(
                        text,
                        Some(LocaleMatch::new(
                            candidate_locale.clone(),
                            candidate_context,
                            id,
                        )),
                    )
                    .with_attempts(attempts));
                }
                attempts.push(LocaleLookupAttempt::new(
                    candidate_locale.clone(),
                    &candidate_context,
                    id,
                    LocaleLookupOutcome::MissingEntry,
                ));
            }
        }
        Ok(LocaleLookupProvenance::untranslated().with_attempts(attempts))
    }

    fn resolve_plural(
        &self,
        id: &str,
        source_singular: &str,
        source_plural: &str,
        count: i64,
        domain: TextDomain,
        locale: &LocaleId,
        variant: Option<&str>,
    ) -> Result<PluralResolution, LocaleError> {
        let context = gettext_context(id, domain);
        let fallbacks = locale.fallback_chain();
        let mut attempts = Vec::new();
        for candidate_context in contexts(&context, variant) {
            for candidate_locale in &fallbacks {
                let Some(header) = self.plural_forms.get(candidate_locale) else {
                    attempts.push(attempt(
                        candidate_locale,
                        &candidate_context,
                        id,
                        None,
                        PluralResolutionOutcome::MissingPluralForms,
                    ));
                    continue;
                };
                let arm = evaluate_plural_form(header, count)
                    .map(PluralArm::new)
                    .map_err(|error| LocaleError::new(error.to_string()))?;
                let Some(entry) = self.plural_entry(
                    candidate_locale,
                    &candidate_context,
                    source_singular,
                    source_plural,
                ) else {
                    attempts.push(attempt(
                        candidate_locale,
                        &candidate_context,
                        id,
                        Some(arm),
                        PluralResolutionOutcome::MissingEntry,
                    ));
                    continue;
                };
                let Some(text) = entry
                    .translations
                    .get(arm.index())
                    .filter(|text| !text.is_empty())
                else {
                    attempts.push(attempt(
                        candidate_locale,
                        &candidate_context,
                        id,
                        Some(arm),
                        PluralResolutionOutcome::MissingTranslation,
                    ));
                    continue;
                };
                attempts.push(attempt(
                    candidate_locale,
                    &candidate_context,
                    id,
                    Some(arm),
                    PluralResolutionOutcome::Matched,
                ));
                return Ok(PluralResolution {
                    translation: Some(PluralTranslation {
                        template: text.clone(),
                        selected_arm: arm.index(),
                        matched: Some(LocaleMatch::new(
                            candidate_locale.clone(),
                            candidate_context,
                            id.to_owned(),
                        )),
                    }),
                    attempts,
                });
            }
        }
        Ok(PluralResolution {
            translation: None,
            attempts,
        })
    }

    fn validated_plural_arm_count(
        &self,
        resolution: &PluralResolution,
    ) -> Result<Option<usize>, LocaleError> {
        let Some(locale) = resolution.matched().map(|matched| matched.locale.as_str()) else {
            return Ok(None);
        };
        self.plural_forms
            .get(locale)
            .map(|header| {
                recite_core::po::validate_plural_rule(header)
                    .map(Some)
                    .map_err(|error| LocaleError::new(error.to_string()))
            })
            .unwrap_or(Ok(None))
    }
}

impl ReciteDialogueCatalog {
    fn lookup_context_for(
        &self,
        locale: &LocaleId,
        context: &str,
        source_text: &str,
    ) -> Option<String> {
        self.translations
            .get(&CatalogKey {
                locale: locale.clone(),
                context: context.to_owned(),
                source_text: source_text.to_owned(),
                plural_source_text: None,
            })
            .and_then(|value| value.translations.first())
            .filter(|text| !text.is_empty())
            .cloned()
    }
}

fn attempt(
    locale: &LocaleId,
    context: &str,
    key: &str,
    selected_arm: Option<PluralArm>,
    outcome: PluralResolutionOutcome,
) -> PluralResolutionAttempt {
    PluralResolutionAttempt {
        locale: locale.clone(),
        context: context.to_owned(),
        key: key.to_owned(),
        selected_arm: selected_arm.map(PluralArm::index),
        outcome,
    }
}
