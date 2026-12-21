use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{CatalogueIdentity, FixtureIdentity};
use recite_core::ChoiceId;
use recite_core::ScalarValue;
use recite_core::compiled::canonical_source_fingerprint;
use recite_runtime::ConditionValue;
use recite_runtime::localisation::{InterpolationValueProvider, LocaleError};
use serde::Deserialize;

use crate::error::FixtureLoadError;
use crate::reply::Replies;

pub fn load_fixture(path: &Path) -> Result<RuntimeFixture, FixtureLoadError> {
    RuntimeFixture::parse(path, &read_text(path)?)
}

/// Loads a fixture with the identity a coverage report records for it and its catalogues.
pub fn load_identified_fixture(
    path: &Path,
) -> Result<(RuntimeFixture, FixtureIdentity), FixtureLoadError> {
    let source = read_text(path)?;
    let fixture = RuntimeFixture::parse(path, &source)?;
    let catalogues = fixture
        .dialogue
        .catalogs
        .values()
        .flatten()
        .map(|catalogue| {
            Ok(CatalogueIdentity {
                path: portable_path(catalogue),
                fingerprint: canonical_source_fingerprint(&read_text(catalogue)?),
            })
        })
        .collect::<Result<_, FixtureLoadError>>()?;
    let identity = FixtureIdentity {
        path: portable_path(path),
        fingerprint: canonical_source_fingerprint(&source),
        locale: fixture.dialogue.locale.clone(),
        catalogues,
    };
    Ok((fixture, identity))
}

fn read_text(path: &Path) -> Result<String, FixtureLoadError> {
    fs::read_to_string(path).map_err(|source| FixtureLoadError::Read {
        path: path.to_owned(),
        source,
    })
}

fn portable_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[derive(Debug, Default, Deserialize)]
#[serde(try_from = "FixtureFile")]
pub struct RuntimeFixture {
    dialogue: FixtureDialogue,
    pub(crate) conditions: BTreeMap<String, Supplied<FixtureConditionValue>>,
    pub(crate) replies: Replies,
    pub(crate) effects: FixtureEffects,
    pub(crate) interpolation_values: FixtureInterpolationValues,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureFile {
    #[serde(default)]
    dialogue: FixtureDialogue,
    #[serde(default)]
    conditions: BTreeMap<String, Supplied<FixtureConditionValue>>,
    choices: Option<BTreeMap<String, Supplied<FixtureChoice>>>,
    #[serde(default)]
    effects: FixtureEffects,
    #[serde(default)]
    interpolation_values: FixtureInterpolationValues,
    #[serde(default, rename = "anchors")]
    _anchors: BTreeMap<String, String>,
}

impl TryFrom<FixtureFile> for RuntimeFixture {
    type Error = String;

    fn try_from(mut file: FixtureFile) -> Result<Self, String> {
        let replies = match (file.dialogue.choices.take(), file.choices) {
            (Some(_), Some(_)) => {
                return Err(
                    "`choices` under [dialogue] replaces the [choices] table; keep only one"
                        .to_owned(),
                );
            }
            (Some(listed), None) => Replies::InPlayOrder(
                listed
                    .into_iter()
                    .map(|reply| {
                        ChoiceId::new(&*reply)
                            .map_err(|error| format!("`{reply}` in `choices`: {error}"))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            (None, Some(keyed)) => Replies::ByPrompt(keyed),
            (None, None) => Replies::default(),
        };
        Ok(Self {
            dialogue: file.dialogue,
            conditions: file.conditions,
            replies,
            effects: file.effects,
            interpolation_values: file.interpolation_values,
        })
    }
}

impl RuntimeFixture {
    /// Parses fixture TOML read from `path`; relative catalogue paths resolve against its folder.
    pub fn parse(path: &Path, source: &str) -> Result<Self, FixtureLoadError> {
        let mut fixture: Self =
            toml::from_str(source).map_err(|source| FixtureLoadError::Toml {
                path: path.to_owned(),
                source,
            })?;
        fixture.dialogue.resolve_paths(path);
        Ok(fixture)
    }

    /// The `[dialogue].scene` the fixture runs, by its ID in `recite.project.toml`.
    #[must_use]
    pub fn scene(&self) -> Option<&str> {
        self.dialogue.scene.as_deref()
    }

    /// The `[dialogue].locale` the scene runs in, as written.
    #[must_use]
    pub fn locale(&self) -> Option<&str> {
        self.dialogue.locale.as_deref()
    }

    /// Whether the fixture gives its replies in the `[choices]` table that `[dialogue] choices`
    /// replaces.
    #[must_use]
    pub fn keys_replies_by_prompt(&self) -> bool {
        matches!(self.replies, Replies::ByPrompt(_))
    }

    /// `[dialogue.catalogs]`: catalogue paths by locale, as written.
    #[must_use]
    pub fn catalogues(&self) -> &BTreeMap<String, Vec<PathBuf>> {
        &self.dialogue.catalogs
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureDialogue {
    scene: Option<String>,
    choices: Option<Vec<String>>,
    locale: Option<String>,
    #[serde(default)]
    catalogs: BTreeMap<String, Vec<PathBuf>>,
}

impl FixtureDialogue {
    fn resolve_paths(&mut self, fixture_path: &Path) {
        let Some(base) = fixture_path.parent() else {
            return;
        };
        for paths in self.catalogs.values_mut() {
            for path in paths {
                if !path.is_absolute() {
                    *path = base.join(&path);
                }
            }
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
pub(crate) struct FixtureInterpolationValues(BTreeMap<String, FixtureInterpolationValue>);

impl InterpolationValueProvider for FixtureInterpolationValues {
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        Ok(self.0.get(name).map(FixtureInterpolationValue::scalar))
    }
}

#[derive(Clone, Debug)]
enum FixtureInterpolationValue {
    String { string: String },
    Integer { int: i64 },
    Float { float: f64 },
    Boolean { r#bool: bool },
}

impl<'de> Deserialize<'de> for FixtureInterpolationValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let tagged = TaggedInterpolationValue::deserialize(deserializer)?;
        match (tagged.string, tagged.int, tagged.float, tagged.r#bool) {
            (Some(string), None, None, None) => Ok(Self::String { string }),
            (None, Some(int), None, None) => Ok(Self::Integer { int }),
            (None, None, Some(float), None) if float.is_finite() => Ok(Self::Float { float }),
            (None, None, Some(_), None) => Err(serde::de::Error::custom(
                "interpolation float must be finite",
            )),
            (None, None, None, Some(r#bool)) => Ok(Self::Boolean { r#bool }),
            _ => Err(serde::de::Error::custom(
                "interpolation value must contain exactly one of string, int, float, or bool",
            )),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaggedInterpolationValue {
    #[serde(default)]
    string: Option<String>,
    #[serde(default)]
    int: Option<i64>,
    #[serde(default)]
    float: Option<f64>,
    #[serde(default)]
    r#bool: Option<bool>,
}

impl FixtureInterpolationValue {
    fn scalar(&self) -> ScalarValue {
        match self {
            Self::String { string } => ScalarValue::String(string.clone()),
            Self::Integer { int } => ScalarValue::Integer(*int),
            Self::Float { float } => ScalarValue::Float(*float),
            Self::Boolean { r#bool } => ScalarValue::Boolean(*r#bool),
        }
    }
}

/// A fixture's value for one condition query, or choice for one prompt: the same every time, or
/// one for each time it is checked or reached.
#[derive(Clone, Debug)]
pub(crate) enum Supplied<T> {
    Always(T),
    /// Each check or visit uses the next. Never empty.
    InTurn(Vec<T>),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Supplied<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged, expecting = "a value, or a list of values")]
        enum Written<T> {
            One(T),
            List(Vec<T>),
        }
        match Written::deserialize(deserializer)? {
            Written::One(value) => Ok(Self::Always(value)),
            Written::List(list) if list.is_empty() => {
                Err(serde::de::Error::custom("a list needs at least one entry"))
            }
            Written::List(list) => Ok(Self::InTurn(list)),
        }
    }
}

impl Supplied<FixtureConditionValue> {
    pub(crate) fn gives(&self, answers: &[ConditionValue]) -> bool {
        match self {
            Self::Always(value) => answers.iter().all(|answer| value.value() == *answer),
            Self::InTurn(list) => {
                answers.len() <= list.len()
                    && answers
                        .iter()
                        .zip(list)
                        .all(|(answer, value)| value.value() == *answer)
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum FixtureConditionValue {
    Bool(bool),
    Enum { r#enum: String },
}

impl FixtureConditionValue {
    pub(crate) fn value(&self) -> ConditionValue {
        match self {
            Self::Bool(value) => ConditionValue::Bool(*value),
            Self::Enum { r#enum } => ConditionValue::EnumVariant(r#enum.clone()),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum FixtureChoice {
    Id(String),
    Index(usize),
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FixtureEffects {
    #[serde(default)]
    pub(crate) auto_ack_blocking: bool,
}
