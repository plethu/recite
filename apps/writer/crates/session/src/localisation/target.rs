//! Catalogue identity and the language used to obtain gettext plural metadata.
use super::messages::{MsgId, text as wording};
use recite_core::{LocaleId, po::PoDocument};
use unic_langid::LanguageIdentifier;

/// Missing Language metadata means a source-only trial; malformed or unregistered metadata is an
/// error.
pub fn document_language(document: &PoDocument) -> Result<Option<LocaleId>, String> {
    document
        .headers()
        .iter()
        .find(|header| header.key().eq_ignore_ascii_case("Language"))
        .map(|header| registered_locale(header.value()))
        .transpose()
}

/// Writer narrows Recite's well-formed locales to tags whose subtags are in the IANA registry, so
/// a typo such as `Language: English` is reported rather than becoming a locale of its own.
fn registered_locale(value: &str) -> Result<LocaleId, String> {
    LocaleId::new(value)
        .ok()
        .filter(|locale| {
            locale
                .as_str()
                .parse::<language_tags::LanguageTag>()
                .is_ok_and(|tag| tag.validate().is_ok())
        })
        .ok_or_else(|| wording(MsgId::WriterInvalidLanguage))
}

pub const COFI: &str = "cy-x-cofi";

#[derive(Clone)]
pub struct TargetLocale {
    locale: LocaleId,
    base: LanguageIdentifier,
}

impl TargetLocale {
    pub fn parse(value: &str) -> Result<Self, String> {
        let value = value.trim();
        let cofi = value.eq_ignore_ascii_case(COFI);
        let locale = registered_locale(if cofi { "cy" } else { value })?;
        let base: LanguageIdentifier = locale
            .as_str()
            .parse()
            .map_err(|_| wording(MsgId::WriterInvalidLanguage))?;
        let known = isolang::Language::from_639_1(base.language.as_str())
            .or_else(|| isolang::Language::from_639_3(base.language.as_str()));
        if known.is_none() || base.language.is_empty() {
            return Err(wording(MsgId::WriterInvalidLanguage));
        }
        let locale = if cofi {
            registered_locale(COFI)?
        } else {
            locale
        };
        Ok(Self { locale, base })
    }

    pub fn base(&self) -> &LanguageIdentifier {
        &self.base
    }
    pub fn is_cofi(&self) -> bool {
        self.locale == COFI
    }
}

impl std::fmt::Display for TargetLocale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.locale.fmt(f)
    }
}
