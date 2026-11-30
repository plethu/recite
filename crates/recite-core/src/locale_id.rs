//! Canonical locale identifiers.
//!
//! [`LocaleId`] is the single owner of locale canonicalisation. Every
//! constructor accepts a BCP-47 language tag, also tolerating the POSIX `_`
//! separator and surrounding whitespace, and stores the tag in its canonical
//! case. Code that holds a `LocaleId` can therefore compare, hash and use it as
//! a catalogue key without re-parsing.
//!
//! The representation stays private so that project-defined locales (#259) can
//! extend the accepted forms and the fallback rule here without changing the
//! callers.

use std::{borrow::Borrow, fmt};

use compact_str::CompactString;
use language_tags::LanguageTag;

/// A canonical, well-formed BCP-47 locale identifier.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct LocaleId(CompactString);

/// Error returned when a value is not a well-formed BCP-47 language tag.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid locale `{value}`; expected a BCP-47 language tag")]
pub struct InvalidLocaleId {
    value: String,
}

impl InvalidLocaleId {
    /// The rejected input, as supplied.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl LocaleId {
    /// Parses and canonicalises a locale.
    ///
    /// Accepts `fr_ca`, ` fr-CA ` and `FR-ca` alike, and yields `fr-CA` for each.
    pub fn new(value: impl AsRef<str>) -> Result<Self, InvalidLocaleId> {
        let value = value.as_ref();
        let invalid = || InvalidLocaleId {
            value: value.to_owned(),
        };
        let tag = value
            .trim()
            .replace('_', "-")
            .parse::<LanguageTag>()
            .map_err(|_| invalid())?;
        Ok(Self(CompactString::from(tag.as_str())))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// This locale followed by each shorter well-formed prefix, most specific
    /// first: `zh-Hant-TW`, `zh-Hant`, `zh`. Prefixes that are not themselves
    /// language tags, such as the bare `x` of a private-use suffix, are skipped.
    #[must_use]
    pub fn fallback_chain(&self) -> Vec<Self> {
        let mut chain = vec![self.clone()];
        let mut current = self.as_str();
        while let Some((parent, _)) = current.rsplit_once('-') {
            if let Ok(parent) = Self::new(parent)
                && !chain.contains(&parent)
            {
                chain.push(parent);
            }
            current = parent;
        }
        chain
    }
}

impl fmt::Display for LocaleId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Borrow<str> for LocaleId {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for LocaleId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<LocaleId> for String {
    fn from(locale: LocaleId) -> Self {
        locale.0.into_string()
    }
}

impl std::str::FromStr for LocaleId {
    type Err = InvalidLocaleId;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<&str> for LocaleId {
    type Error = InvalidLocaleId;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<String> for LocaleId {
    type Error = InvalidLocaleId;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl PartialEq<str> for LocaleId {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for LocaleId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

#[cfg(test)]
mod tests {
    use super::LocaleId;

    fn locale(value: &str) -> LocaleId {
        LocaleId::new(value).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn canonicalises_separator_case_and_whitespace() {
        for input in ["fr-CA", "fr_CA", "FR-ca", " fr_ca\n"] {
            assert_eq!(locale(input).as_str(), "fr-CA", "{input:?}");
        }
        assert_eq!(locale("zh-hant-tw").as_str(), "zh-Hant-TW");
        assert_eq!(locale("cy-x-cofi").as_str(), "cy-x-cofi");
    }

    #[test]
    fn rejects_malformed_tags_with_the_original_value() {
        for input in ["", "   ", "fr--CA", "not a locale", "fr-CA-"] {
            let error = LocaleId::new(input).expect_err(input);
            assert_eq!(error.value(), input);
        }
    }

    #[test]
    fn fallback_chain_truncates_to_well_formed_prefixes() {
        let chain = |value: &str| {
            locale(value)
                .fallback_chain()
                .iter()
                .map(LocaleId::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(chain("zh-Hant-TW"), ["zh-Hant-TW", "zh-Hant", "zh"]);
        assert_eq!(chain("cy-x-cofi"), ["cy-x-cofi", "cy"]);
        assert_eq!(chain("fr"), ["fr"]);
    }
}
