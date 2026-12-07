//! Shared map geometry and personal placement; dialogue semantics stay in the model.
pub mod camera;
pub mod layout;
pub mod navigation;
pub mod placement;
pub mod routing;
pub mod scope;
pub mod synopsis;
pub mod topology;

/// Prose is replaced by a structural overview below this camera scale.
pub const DIALOGUE_ZOOM: f32 = 0.6;

/// A count of cards, columns, slots or lanes as a factor of a map length.
#[expect(
    clippy::cast_precision_loss,
    reason = "a map's counts stay far below 2^24, past which f32 stops counting exactly"
)]
pub fn length(count: usize) -> f32 {
    count as f32
}

/// A window measure in the map's f32 space, which holds any window's coordinates.
#[expect(
    clippy::cast_possible_truncation,
    reason = "window coordinates and pointer deltas are far inside f32's range"
)]
pub fn narrow(value: f64) -> f32 {
    value as f32
}
