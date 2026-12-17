//! A project's settings with its words read, from which checkers are built.

#[cfg(feature = "harper")]
use std::{collections::BTreeSet, fs, io::ErrorKind, path::Path};

#[cfg(feature = "harper")]
use crate::parse_words;
use crate::{ProseChecker, ProseSettings, ProseSetupError};

/// A project's settings with its dictionaries read, for building one checker per thread
/// without reading them again.
#[derive(Debug)]
pub struct LoadedProseSettings {
    #[cfg(feature = "harper")]
    settings: ProseSettings,
    #[cfg(feature = "harper")]
    words: BTreeSet<String>,
    /// Builds without the `harper` feature have no engine, so no value of this type.
    #[cfg(not(feature = "harper"))]
    no_engine: !,
}

#[cfg(feature = "harper")]
impl LoadedProseSettings {
    /// Reads the project's dictionaries and adds its speaker names.
    pub fn load(settings: ProseSettings) -> Result<Self, ProseSetupError> {
        let mut words = load_words(settings.dictionaries())?;
        words.extend(settings.speaker_words().map(ToOwned::to_owned));
        Ok(Self { settings, words })
    }

    /// A checker with these settings and words, using the Harper engine. Building one takes a
    /// few hundred milliseconds.
    #[must_use]
    pub fn checker(&self) -> ProseChecker {
        let engine = crate::HarperEngine::new(
            self.settings.language(),
            self.words.iter().map(String::as_str),
            self.settings.ignored_rules(),
        );
        ProseChecker::with_engine(self.settings.clone(), Box::new(engine))
    }
}

#[cfg(feature = "harper")]
/// Words from every configured dictionary, deduplicated and sorted.
fn load_words(paths: &[impl AsRef<Path>]) -> Result<BTreeSet<String>, ProseSetupError> {
    let mut words = BTreeSet::new();
    for path in paths {
        let path = path.as_ref();
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(ProseSetupError::Dictionary {
                    path: path.display().to_string(),
                    detail: error.to_string(),
                });
            }
        };
        words.extend(parse_words(&text).map(ToOwned::to_owned));
    }
    Ok(words)
}

#[cfg(not(feature = "harper"))]
impl LoadedProseSettings {
    /// Without an engine there is nothing to load the words for.
    pub fn load(_settings: ProseSettings) -> Result<Self, ProseSetupError> {
        Err(ProseSetupError::Unavailable)
    }

    #[must_use]
    pub fn checker(&self) -> ProseChecker {
        self.no_engine
    }
}
