use recite_core::{
    InvalidLocaleId,
    compiled::{CompiledAssetDecodeError, FlatAssetError, views::DialogueReadError},
};
use recite_runtime::snapshot::DialogueSessionSnapshotError;
use recite_runtime::{ConditionEvaluationErrorKind, DialogueError};

#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdapterErrorKind {
    Validation,
    AssetLoadOrDecode,
    StaleOrIncompatibleAsset,
    SchemaMismatch,
    NoActiveSession,
    SessionAlreadyActive,
    UnknownStartBlock,
    InvalidChoice,
    StaleChoice,
    UnavailableChoice,
    MissingConditionHandler,
    ConditionEvaluationFailed,
    InvalidConditionResult,
    EffectAcknowledgement,
    SaveLoadIncompatibility,
    RejectedChangedAssetRefresh,
    Localisation,
    /// Dialogue content caused a runtime fault (e.g. an infinite divert loop
    /// that exceeded the traversal safety cap). This is a dialogue authoring
    /// bug, not an asset compatibility problem.
    DialogueFault,
}

impl AdapterErrorKind {
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Validation => "validation_error",
            Self::AssetLoadOrDecode => "asset_load_or_decode_error",
            Self::StaleOrIncompatibleAsset => "stale_or_incompatible_asset_error",
            Self::SchemaMismatch => "schema_mismatch_error",
            Self::NoActiveSession => "no_active_session_error",
            Self::SessionAlreadyActive => "session_already_active_error",
            Self::UnknownStartBlock => "unknown_start_block_error",
            Self::InvalidChoice => "invalid_choice_error",
            Self::StaleChoice => "stale_choice_error",
            Self::UnavailableChoice => "unavailable_choice_error",
            Self::MissingConditionHandler => "missing_condition_handler_error",
            Self::ConditionEvaluationFailed => "condition_evaluation_error",
            Self::InvalidConditionResult => "invalid_condition_result_error",
            Self::EffectAcknowledgement => "effect_acknowledgement_error",
            Self::SaveLoadIncompatibility => "save_load_incompatibility_error",
            Self::RejectedChangedAssetRefresh => "rejected_changed_asset_refresh_error",
            Self::Localisation => "localisation_error",
            Self::DialogueFault => "dialogue_fault_error",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct AdapterError {
    kind: AdapterErrorKind,
    code: &'static str,
    message: String,
}

impl AdapterError {
    #[must_use]
    pub fn new(kind: AdapterErrorKind) -> Self {
        let code = kind.code();
        Self {
            kind,
            code,
            message: code.to_owned(),
        }
    }

    #[must_use]
    pub fn with_detail(kind: AdapterErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            code: kind.code(),
            message: message.into(),
        }
    }

    #[must_use]
    pub fn kind(&self) -> AdapterErrorKind {
        self.kind
    }

    #[must_use]
    pub fn code(&self) -> &'static str {
        self.code
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

pub type AdapterResult<T> = Result<T, AdapterError>;

impl From<InvalidLocaleId> for AdapterError {
    fn from(error: InvalidLocaleId) -> Self {
        AdapterError::with_detail(AdapterErrorKind::Localisation, error.to_string())
    }
}

impl From<CompiledAssetDecodeError> for AdapterError {
    fn from(error: CompiledAssetDecodeError) -> Self {
        AdapterError::with_detail(AdapterErrorKind::AssetLoadOrDecode, error.to_string())
    }
}

impl From<FlatAssetError> for AdapterError {
    fn from(error: FlatAssetError) -> Self {
        Self::with_detail(AdapterErrorKind::AssetLoadOrDecode, error.to_string())
    }
}

impl From<DialogueReadError> for AdapterError {
    fn from(error: DialogueReadError) -> Self {
        Self::with_detail(AdapterErrorKind::AssetLoadOrDecode, error.to_string())
    }
}

impl From<DialogueError> for AdapterError {
    fn from(error: DialogueError) -> Self {
        let kind = match error {
            DialogueError::UnknownBlock { .. } => AdapterErrorKind::UnknownStartBlock,
            DialogueError::UnsupportedCompiledFormat { .. }
            | DialogueError::AssetMismatch { .. }
            | DialogueError::AssetContentMismatch { .. } => {
                AdapterErrorKind::StaleOrIncompatibleAsset
            }
            DialogueError::TraversalLimitExceeded { .. } => AdapterErrorKind::DialogueFault,
            DialogueError::MalformedCompiledAsset { .. } => AdapterErrorKind::AssetLoadOrDecode,
            DialogueError::InvalidChoice { .. } => AdapterErrorKind::InvalidChoice,
            DialogueError::NoPromptPending { .. }
            | DialogueError::PromptPending { .. }
            | DialogueError::NoPromptToRecheck => AdapterErrorKind::StaleChoice,
            DialogueError::UnavailableChoice { .. } => AdapterErrorKind::UnavailableChoice,
            DialogueError::WrongEffectAcknowledgement { .. }
            | DialogueError::NoEffectPending { .. }
            | DialogueError::EffectPending { .. } => AdapterErrorKind::EffectAcknowledgement,
            DialogueError::ConditionEvaluationFailed { kind, .. } => match kind {
                ConditionEvaluationErrorKind::MissingHandler => {
                    AdapterErrorKind::MissingConditionHandler
                }
                ConditionEvaluationErrorKind::EvaluationFailed => {
                    AdapterErrorKind::ConditionEvaluationFailed
                }
                ConditionEvaluationErrorKind::InvalidResult => {
                    AdapterErrorKind::InvalidConditionResult
                }
                _ => AdapterErrorKind::ConditionEvaluationFailed,
            },
            DialogueError::ConditionResultTypeMismatch { .. }
            | DialogueError::UnhandledConditionEnumVariant { .. } => {
                AdapterErrorKind::InvalidConditionResult
            }
            DialogueError::ConditionDepthLimitExceeded { .. } => {
                AdapterErrorKind::ConditionEvaluationFailed
            }
            DialogueError::InterpolationValueFailed { .. }
            | DialogueError::MissingInterpolationValue { .. }
            | DialogueError::InvalidInterpolationSyntax { .. }
            | DialogueError::InvalidPluralCount { .. }
            | DialogueError::LocaleLookupFailed { .. } => AdapterErrorKind::Localisation,
            DialogueError::SessionEnded => AdapterErrorKind::NoActiveSession,
            // `DialogueError` may grow; until a new variant is mapped, report a runtime fault.
            _ => AdapterErrorKind::DialogueFault,
        };
        AdapterError::with_detail(kind, error.to_string())
    }
}

impl From<DialogueSessionSnapshotError> for AdapterError {
    fn from(error: DialogueSessionSnapshotError) -> Self {
        let kind = match error {
            DialogueSessionSnapshotError::Runtime(error) => return Self::from(error),
            DialogueSessionSnapshotError::SchemaMismatch { .. } => AdapterErrorKind::SchemaMismatch,
            // Every other snapshot failure, including future ones, is about
            // the save data rather than the asset or the live session.
            _ => AdapterErrorKind::SaveLoadIncompatibility,
        };
        AdapterError::with_detail(kind, error.to_string())
    }
}

impl AdapterError {
    /// Maps a failure to restore save data. A save made against another
    /// asset is a save/load incompatibility, not a stale live asset.
    pub(crate) fn from_restore_error(error: DialogueSessionSnapshotError) -> Self {
        match &error {
            DialogueSessionSnapshotError::Runtime(
                DialogueError::AssetMismatch { .. } | DialogueError::AssetContentMismatch { .. },
            ) => Self::with_detail(AdapterErrorKind::SaveLoadIncompatibility, error.to_string()),
            _ => Self::from(error),
        }
    }
}
