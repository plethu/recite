use recite_core::{ChoiceId, EffectId};

use crate::{
    ChoiceAvailability, ConditionEvaluationErrorKind, ConditionExpectedType, DialogueEffectMode,
};

/// Runtime error for deterministic traversal over compiled dialogue assets.
///
/// A new variant also needs its category in `recite-adapter`'s `From<DialogueError>` mapping;
/// until then the adapter reports it as a generic dialogue fault.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum DialogueError {
    #[error("unknown block `{block}`")]
    UnknownBlock { block: String },
    #[error(
        "unsupported compiled asset format {format_version} with compatibility version {compiler_compatibility_version}"
    )]
    UnsupportedCompiledFormat {
        format_version: u16,
        compiler_compatibility_version: u16,
    },
    #[error(
        "session is for asset `{expected_asset_id}` ({expected_format_version}/{expected_compiler_compatibility_version}) but got `{actual_asset_id}` ({actual_format_version}/{actual_compiler_compatibility_version})"
    )]
    AssetMismatch {
        expected_asset_id: String,
        actual_asset_id: String,
        expected_format_version: u16,
        actual_format_version: u16,
        expected_compiler_compatibility_version: u16,
        actual_compiler_compatibility_version: u16,
    },
    #[error(
        "session is for a different compiled asset payload `{asset_id}`: {difference} from the provided compiled asset"
    )]
    AssetContentMismatch {
        asset_id: String,
        difference: AssetContentDifference,
    },
    #[error("malformed compiled asset: {reason}")]
    MalformedCompiledAsset { reason: String },
    #[error("session is waiting for effect `{effect}` to be acknowledged")]
    EffectPending { effect: EffectId },
    #[error("effect `{effect}` was acknowledged with no pending effect")]
    NoEffectPending { effect: EffectId },
    #[error("effect acknowledgement `{actual}` does not match pending effect `{expected}`")]
    WrongEffectAcknowledgement {
        expected: EffectId,
        actual: EffectId,
    },
    #[error("session is waiting for a choice selection")]
    PromptPending { choices: Vec<ChoiceId> },
    #[error("choice `{choice}` was selected with no pending prompt")]
    NoPromptPending { choice: ChoiceId },
    #[error("choice `{choice}` is not available in the pending prompt")]
    InvalidChoice {
        choice: ChoiceId,
        prompt_choices: Vec<ChoiceId>,
    },
    #[error(fmt = fmt_unavailable_choice)]
    UnavailableChoice {
        choice: ChoiceId,
        availability: Box<ChoiceAvailability>,
    },
    #[error("condition `{function}` failed: {reason}")]
    ConditionEvaluationFailed {
        function: String,
        reason: String,
        kind: ConditionEvaluationErrorKind,
    },
    #[error("condition `{function}` returned {actual} but runtime expected {expected}")]
    ConditionResultTypeMismatch {
        function: String,
        expected: ConditionExpectedType,
        actual: ConditionExpectedType,
    },
    #[error("condition expression exceeded maximum evaluation depth {limit}")]
    ConditionDepthLimitExceeded { limit: usize },
    #[error("interpolation value `{name}` failed: {reason}")]
    InterpolationValueFailed { name: String, reason: String },
    #[error("missing interpolation value `{name}`")]
    MissingInterpolationValue { name: String },
    #[error("invalid interpolation syntax: {reason}")]
    InvalidInterpolationSyntax { reason: String },
    #[error("locale lookup for `{id}` failed: {reason}")]
    LocaleLookupFailed { id: String, reason: String },
    #[error("plural count value `{name}` is invalid: {reason}")]
    InvalidPluralCount { name: String, reason: String },
    #[error("session has already ended")]
    SessionEnded,
    #[error("runtime traversal exceeded {limit} internal steps")]
    TraversalLimitExceeded { limit: usize },
}

/// The first compiled asset identity field that differs from the asset a
/// session runs or was saved against, in the order the runtime checks them.
///
/// Restore compares schemas before anything else and reports a difference as
/// [`DialogueSessionSnapshotError::SchemaMismatch`](crate::snapshot::DialogueSessionSnapshotError::SchemaMismatch),
/// so [`Self::SchemaFingerprint`] comes only from live sessions.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssetContentDifference {
    CompilerVersion,
    SourceMap,
    SchemaFingerprint,
    SourceFingerprints,
    CompiledPayload,
}

impl std::fmt::Display for AssetContentDifference {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::CompilerVersion => "compiler version differs",
            Self::SourceMap => "source map id differs",
            Self::SchemaFingerprint => "schema fingerprint differs",
            Self::SourceFingerprints => "source fingerprints differ",
            Self::CompiledPayload => "compiled payload fingerprint differs",
        })
    }
}

fn fmt_unavailable_choice(
    choice: &ChoiceId,
    availability: &ChoiceAvailability,
    formatter: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result {
    write!(formatter, "choice `{choice}` is unavailable")?;
    if let Some(reason) = availability.primary_reason() {
        write!(formatter, ": {}", reason.text)?;
    }
    Ok(())
}

impl std::fmt::Display for ConditionExpectedType {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bool => formatter.write_str("bool"),
            Self::Enum => formatter.write_str("enum"),
        }
    }
}

impl std::fmt::Display for DialogueEffectMode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Deferred => formatter.write_str("deferred"),
            Self::Immediate => formatter.write_str("immediate"),
            Self::Blocking => formatter.write_str("blocking"),
        }
    }
}
