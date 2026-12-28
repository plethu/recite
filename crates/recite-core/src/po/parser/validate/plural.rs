use super::super::types::PoFieldTarget;
use super::super::{PluralRule, PoParseError};
use super::markup::validate_translation_markup;
use super::placeholders::{placeholder_names, validate_translation};
use crate::markup::DeclaredTags;
use crate::po::{PluralArm, PluralSources, PoEntry};

pub(crate) fn validate_plural_translations(
    name: &str,
    source: &str,
    entry: &PoEntry,
    rule: &PluralRule,
    tags: &DeclaredTags,
) -> Result<(), PoParseError> {
    let line = entry.start_line;
    let sources = PluralSources {
        singular: &entry.source_text,
        plural: entry.plural_source_text.as_deref().unwrap_or_default(),
    };
    for (index, translation) in entry.plural_translations.iter().enumerate() {
        let text = translation.text();
        if text.is_empty() {
            continue;
        }
        let arm = PluralArm::new(index);
        let target = PoFieldTarget::PluralTranslation(arm);
        sources.check(
            arm,
            || rule.is_for_one_count(arm),
            |source_text| {
                let names =
                    placeholder_names(name, source, line, &entry.fields, target, source_text)?;
                validate_translation(name, source, line, &entry.fields, target, &names, text)?;
                validate_translation_markup(
                    name,
                    source,
                    tags,
                    &entry.fields,
                    target,
                    source_text,
                    text,
                )
            },
        )?;
    }
    Ok(())
}
