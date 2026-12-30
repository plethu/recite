use recite_core::{ChoiceId, LineId, LocaleId, compiled::CompiledAssetId};
use serde::{Deserialize, Serialize};

use super::Occurrence;

/// Authored identity, scoped to the compiled asset's logical ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum AuthoredText {
    Line {
        #[serde(serialize_with = "asset_str", deserialize_with = "asset_id")]
        asset: CompiledAssetId,
        #[serde(serialize_with = "display_str", deserialize_with = "line_id")]
        id: LineId,
    },
    Choice {
        #[serde(serialize_with = "asset_str", deserialize_with = "asset_id")]
        asset: CompiledAssetId,
        #[serde(serialize_with = "display_str", deserialize_with = "choice_id")]
        id: ChoiceId,
        #[serde(
            serialize_with = "optional_line_str",
            deserialize_with = "optional_line_id"
        )]
        echo_line: Option<LineId>,
    },
}

impl AuthoredText {
    pub(super) const fn is_choice(&self) -> bool {
        matches!(self, Self::Choice { .. })
    }
}

/// Final player-facing values. `None` locale denotes source text.
/// Use `voice` for a host-resolvable reference to the audio cue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct DisplayedText {
    pub text: String,
    pub speaker: Option<String>,
    #[serde(serialize_with = "optional_str", deserialize_with = "optional_locale")]
    pub locale: Option<LocaleId>,
    pub voice: Option<String>,
}

impl DisplayedText {
    #[must_use]
    pub fn new(text: impl Into<String>, locale: Option<LocaleId>) -> Self {
        Self {
            text: text.into(),
            speaker: None,
            locale,
            voice: None,
        }
    }
}

/// One confirmed on-screen occurrence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntry {
    pub(super) occurrence: Occurrence,
    pub(super) authored: AuthoredText,
    pub(super) displayed: DisplayedText,
}

impl HistoryEntry {
    #[must_use]
    pub const fn occurrence(&self) -> Occurrence {
        self.occurrence
    }

    #[must_use]
    pub const fn authored(&self) -> &AuthoredText {
        &self.authored
    }

    #[must_use]
    pub const fn displayed(&self) -> &DisplayedText {
        &self.displayed
    }
}

fn display_str<T: std::fmt::Display, S: serde::Serializer>(
    value: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
}

fn optional_str<T: AsRef<str>, S: serde::Serializer>(
    value: &Option<T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    value.as_ref().map(AsRef::as_ref).serialize(serializer)
}

fn asset_str<S: serde::Serializer>(
    value: &CompiledAssetId,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.as_str())
}

fn asset_id<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<CompiledAssetId, D::Error> {
    CompiledAssetId::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

fn line_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<LineId, D::Error> {
    LineId::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

fn choice_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<ChoiceId, D::Error> {
    ChoiceId::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

fn optional_locale<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<LocaleId>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(LocaleId::new)
        .transpose()
        .map_err(serde::de::Error::custom)
}

fn optional_line_id<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<LineId>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(LineId::new)
        .transpose()
        .map_err(serde::de::Error::custom)
}

fn optional_line_str<S: serde::Serializer>(
    value: &Option<LineId>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    value.as_ref().map(LineId::as_str).serialize(serializer)
}
