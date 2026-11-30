use recite_runtime::{DialoguePlural, DialoguePluralResolution, DialoguePluralResolutionOutcome};

use crate::preview_hash_primitives::hash_optional_u64;
use crate::preview_hash_primitives::{
    hash_i64, hash_len, hash_optional_text, hash_text, hash_u64, tag,
};

pub(super) fn hash_plural(hasher: &mut blake3::Hasher, plural: &DialoguePlural) {
    hash_text(hasher, &plural.singular_source_text);
    hash_text(hasher, &plural.plural_source_text);
    hash_i64(hasher, plural.count);
    hash_u64(hasher, plural.selected_arm as u64);
    hash_plural_resolution(hasher, &plural.resolution, plural.selected_arm);
}

/// Hashes the resolution as the flat record it replaced (match fields, then
/// matched and source-fallback arms, then outcome) so digests stay stable.
fn hash_plural_resolution(
    hasher: &mut blake3::Hasher,
    resolution: &DialoguePluralResolution,
    selected_arm: usize,
) {
    hash_len(hasher, resolution.attempts.len());
    for attempt in &resolution.attempts {
        hash_text(hasher, &attempt.locale);
        hash_text(hasher, &attempt.context);
        hash_text(hasher, &attempt.key);
        hash_optional_u64(hasher, attempt.selected_arm.map(|arm| arm as u64));
        tag(
            hasher,
            match attempt.outcome {
                recite_runtime::localisation::PluralResolutionOutcome::MissingPluralForms => 0,
                recite_runtime::localisation::PluralResolutionOutcome::MissingEntry => 1,
                recite_runtime::localisation::PluralResolutionOutcome::MissingTranslation => 2,
                recite_runtime::localisation::PluralResolutionOutcome::Matched => 3,
            },
        );
    }
    let (matched, matched_arm, source_fallback_arm, outcome) = match &resolution.outcome {
        DialoguePluralResolutionOutcome::Translated { matched } => {
            (matched.as_ref(), Some(selected_arm), None, 0)
        }
        DialoguePluralResolutionOutcome::EnglishSourceFallback => {
            (None, None, Some(selected_arm), 1)
        }
    };
    hash_optional_text(hasher, matched.map(|matched| matched.locale.as_str()));
    hash_optional_text(hasher, matched.map(|matched| matched.context.as_str()));
    hash_optional_text(hasher, matched.map(|matched| matched.key.as_str()));
    hash_optional_u64(hasher, matched_arm.map(|arm| arm as u64));
    hash_optional_u64(hasher, source_fallback_arm.map(|arm| arm as u64));
    tag(hasher, outcome);
}
