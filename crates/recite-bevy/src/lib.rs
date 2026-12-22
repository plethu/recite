//! Bevy 0.20 companion for Recite compiled dialogue.
//!
//! Add [`RecitePlugin`] after Bevy's `AssetPlugin`. Send [`ReciteRequest`] messages in order and
//! read [`ReciteOutput`] messages after [`ReciteSet::ProcessRequests`]; the [`ReciteOwner`]
//! resource holds that session. For more at once, spawn a [`ReciteSession`] for each.
//! The adapter never executes game-side effects.

mod asset;
mod context;
mod output;
mod plugin;
mod schema;
mod session;

pub use asset::{
    ReciteAssetFreshness, ReciteAssetImport, ReciteAssetStatus, ReciteDialogueAsset,
    ReciteDialogueLoadError, ReciteDialogueLoader, ReciteRevision,
};
pub use context::{
    ReciteCatalog, ReciteConditions, ReciteInterpolation, ReciteSessionInterpolation,
};
pub use output::{
    OutputSequence, ReciteOutput, ReciteOutputValue, ReciteSessionMissing, ReciteSessionOutput,
};
pub use plugin::{RecitePlugin, ReciteReloadPlugin, ReciteSet};
pub use schema::{
    ConditionBuilder, EffectBuilder, ReciteEnum, ReciteSchema, ReciteType, SchemaRegistrationError,
};
pub use session::{
    ReciteOwner, ReciteRequest, ReciteRestore, ReciteSession, ReciteSessionRequest, ReciteStart,
};

pub use recite_adapter::{AdapterError, AdapterErrorKind, ReciteDialogueCatalog, ReloadFallback};
