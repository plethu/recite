use unic_langid::{LanguageIdentifier, langid};

pub const DEFAULT_LOCALE: &str = "en-US";

pub fn fallback_chain(requested: &LanguageIdentifier) -> Vec<LanguageIdentifier> {
    let mut locales = vec![requested.clone()];
    if requested.region.is_some() {
        let language_only = requested
            .language
            .to_string()
            .parse()
            .unwrap_or_else(|_| default_locale());
        if !locales.contains(&language_only) {
            locales.push(language_only);
        }
    }
    let default = default_locale();
    if !locales.contains(&default) {
        locales.push(default);
    }
    locales
}

fn default_locale() -> LanguageIdentifier {
    langid!("en-US")
}
