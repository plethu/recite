use bevy_app::{App, Plugin, Update};
use bevy_asset::AssetApp;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};

use crate::asset::{AssetCache, failed_assets, refresh_assets};
use crate::context::{ReciteCatalog, ReciteConditions, ReciteInterpolation};
use crate::handlers::{
    Acknowledgement, ReciteEffectFailed, ReciteHandlers, check_assets, deliver_effects,
};
#[cfg(debug_assertions)]
use crate::session::reload_sessions;
use crate::session::{RequestCursors, process_requests};
use crate::{
    ReciteAssetStatus, ReciteDialogueAsset, ReciteDialogueLoader, ReciteEffectMessage,
    ReciteEndingMessage, ReciteErrorMessage, ReciteLineMessage, ReciteOutput, ReciteOwner,
    RecitePromptMessage, ReciteRequest, ReciteResumeFallbackMessage, ReciteSessionMissing,
    ReciteSessionOutput, ReciteSessionRequest,
};

/// Public schedule boundaries. Prepare game state before `ProcessRequests`,
/// then read ordered output after it in `Output`.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ReciteSet {
    PrepareContext,
    ProcessRequests,
    Output,
}

/// Bevy asset, message and session integration. In builds with debug assertions, running sessions
/// move to a reloaded asset.
pub struct RecitePlugin;

impl Plugin for RecitePlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<ReciteDialogueAsset>()
            .init_asset_loader::<ReciteDialogueLoader>()
            .init_resource::<AssetCache>()
            .init_resource::<ReciteOwner>()
            .init_resource::<ReciteConditions>()
            .init_resource::<ReciteCatalog>()
            .init_resource::<ReciteInterpolation>()
            .init_resource::<RequestCursors>()
            .init_resource::<ReciteHandlers>()
            .add_message::<ReciteRequest>()
            .add_message::<ReciteOutput>()
            .add_message::<ReciteSessionRequest>()
            .add_message::<ReciteSessionOutput>()
            .add_message::<ReciteLineMessage>()
            .add_message::<RecitePromptMessage>()
            .add_message::<ReciteEffectMessage>()
            .add_message::<ReciteEndingMessage>()
            .add_message::<ReciteErrorMessage>()
            .add_message::<ReciteResumeFallbackMessage>()
            .add_message::<ReciteSessionMissing>()
            .add_message::<ReciteAssetStatus>()
            .add_message::<Acknowledgement>()
            .add_message::<ReciteEffectFailed>()
            .configure_sets(
                Update,
                (
                    ReciteSet::PrepareContext,
                    ReciteSet::ProcessRequests,
                    ReciteSet::Output,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (refresh_assets, failed_assets, check_assets)
                    .chain()
                    .in_set(ReciteSet::PrepareContext),
            )
            .add_systems(Update, process_requests.in_set(ReciteSet::ProcessRequests))
            .add_systems(Update, deliver_effects.in_set(ReciteSet::Output));
        // Shipped dialogue doesn't change under a player, so release builds leave this out.
        #[cfg(debug_assertions)]
        app.add_systems(
            Update,
            reload_sessions
                .after(process_requests)
                .in_set(ReciteSet::ProcessRequests),
        );
    }
}
