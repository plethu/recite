use bevy_app::{App, Plugin, Update};
use bevy_asset::AssetApp;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};

use crate::asset::{AssetCache, failed_assets, refresh_assets};
use crate::context::{ReciteCatalog, ReciteConditions, ReciteInterpolation};
use crate::session::{RequestCursors, process_requests, reload_sessions};
use crate::{
    ReciteAssetStatus, ReciteDialogueAsset, ReciteDialogueLoader, ReciteOutput, ReciteOwner,
    ReciteRequest, ReciteSessionMissing, ReciteSessionOutput, ReciteSessionRequest,
};

/// Public schedule boundaries. Prepare game state before `ProcessRequests`,
/// then read ordered output after it in `Output`.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ReciteSet {
    PrepareContext,
    ProcessRequests,
    Output,
}

/// Bevy asset, message and session integration.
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
            .add_message::<ReciteRequest>()
            .add_message::<ReciteOutput>()
            .add_message::<ReciteSessionRequest>()
            .add_message::<ReciteSessionOutput>()
            .add_message::<ReciteSessionMissing>()
            .add_message::<ReciteAssetStatus>()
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
                (refresh_assets, failed_assets)
                    .chain()
                    .in_set(ReciteSet::PrepareContext),
            )
            .add_systems(Update, process_requests.in_set(ReciteSet::ProcessRequests));
    }
}

/// Switches running conversations to a reloaded dialogue asset at the same point.
///
/// Add this after [`RecitePlugin`] in development builds. Keep the asset's handle, because Bevy
/// drops assets with no handles.
pub struct ReciteReloadPlugin;

impl Plugin for ReciteReloadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            reload_sessions
                .after(process_requests)
                .in_set(ReciteSet::ProcessRequests),
        );
    }
}
