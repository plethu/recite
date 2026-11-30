use recite_core::{LocaleId, po::PoDocument};

use super::{CatalogIdentity, CatalogSummaryError};

pub(super) fn declared_language(
    document: &PoDocument,
    identity: &CatalogIdentity,
) -> Result<Option<LocaleId>, CatalogSummaryError> {
    let Some(header) = document
        .headers()
        .iter()
        .find(|header| header.key().eq_ignore_ascii_case("Language"))
    else {
        return Ok(None);
    };
    let language = LocaleId::new(header.value())?;
    if language != *identity.locale() {
        return Err(CatalogSummaryError::CatalogLocaleMismatch {
            identity: identity.clone(),
            language,
        });
    }
    Ok(Some(language))
}
