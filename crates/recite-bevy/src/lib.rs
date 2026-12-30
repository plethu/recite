//! Bevy 0.20 companion for Recite compiled dialogue.
//!
//! Add [`RecitePlugin`] after Bevy's `AssetPlugin`. Send [`ReciteRequest`] messages in order and
//! read [`ReciteOutput`] messages after [`ReciteSet::ProcessRequests`]; the [`ReciteOwner`]
//! resource holds that session. For more at once, spawn a [`ReciteSession`] for each.
//! Systems in [`ReciteSet::Output`] can also read a single kind of output, such as
//! [`ReciteLineMessage`]. The ordered batches contain the full result of each request.
//! The adapter never executes game-side effects.

mod asset;
mod context;
mod handlers;
mod output;
mod plugin;
mod schema;
mod session;
mod typed;

pub use asset::{
    ReciteAssetFreshness, ReciteAssetImport, ReciteAssetStatus, ReciteDialogueAsset,
    ReciteDialogueLoadError, ReciteDialogueLoader, ReciteRevision,
};
pub use context::{
    ReciteCatalog, ReciteConditions, ReciteInterpolation, ReciteSessionInterpolation,
};
pub use handlers::{
    ReciteAck, ReciteAppExt, ReciteConditionCall, ReciteEffectCall, ReciteEffectFailed,
    ReciteEffectProblem, ReciteUnhandledCall, unhandled_calls,
};
pub use output::{
    OutputPosition, OutputSequence, ReciteChoiceAccepted, ReciteEffectMessage, ReciteEndingMessage,
    ReciteErrorMessage, ReciteLineMessage, ReciteOutput, ReciteOutputValue, RecitePromptMessage,
    ReciteResumeFallbackMessage, ReciteSessionMissing, ReciteSessionOutput,
};
pub use plugin::{RecitePlugin, ReciteSet};
pub use schema::{
    ConditionBuilder, EffectBuilder, ReciteEnum, ReciteSchema, ReciteType, SchemaRegistrationError,
};
pub use session::{
    ReciteOwner, ReciteRequest, ReciteRestore, ReciteSession, ReciteSessionRequest, ReciteStart,
};

pub use typed::{
    ReciteAnswer, ReciteArgument, ReciteArgumentError, ReciteCall, ReciteCondition, ReciteEffect,
    ReciteEnumValues, ReciteParameter, ReciteSymbols,
};

// The derives name these through this crate, so a game needs no other Recite dependency for them.
pub use recite_bevy_macros::{ReciteCondition, ReciteEffect, ReciteId, ReciteSymbols};
pub use recite_core::{ast::EffectMode, schema::SchemaTypeRef};
pub use recite_runtime::{ConditionValue, DialogueArgument};

pub use recite_adapter::scrollback;
pub use recite_adapter::{AdapterError, AdapterErrorKind, ReciteDialogueCatalog, ReloadFallback};
