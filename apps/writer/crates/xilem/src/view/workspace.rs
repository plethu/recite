//! Stable pane slots change placement without replacing mounted editor state.
use super::*;
use crate::map::Workspace;
use crate::presentation::group::named;
use crate::presentation::pane;
use crate::presentation::segments::{segment, segments};
use crate::presentation::{Page, space};
use recite_config::{WriterPaneSide, WriterPresentationField};
use xilem::masonry::layout::Dim;
use xilem::views::portal;
use xilem::views::{GridExt, GridTrackSize, grid, indexed_stack};
pub(crate) mod sheet;
use crate::presentation::grid::Grid;
use recite_writer_app::COMPACT_WINDOW;

pub(crate) struct Layout {
    pub map: f64,
    /// The width of the manuscript's columns: margin, measure and any destination column.
    pub script: f64,
    script_pane: f64,
    pub compact_split: bool,
    pub split_available: bool,
    /// Script's paper: a sheet on the desk or full-bleed, and its columns.
    pub grid: Grid,
    available: f64,
}
impl Layout {
    pub fn resolve(state: &Writer) -> Self {
        let available = state.content_width();
        let workspace = state.visible_workspace();
        let preferred = f64::from(
            state
                .config
                .writer
                .presentation
                .value(WriterPresentationField::ScriptWidth),
        );
        let scale = f64::from(state.ui_scale());
        let minimum_map = 320. * scale;
        // Prose has its own reading size, but the surrounding controls still scale.
        let minimum_script = preferred.max(400. * scale);
        let split_available = available >= minimum_script + minimum_map + 20.;
        let compact_split = workspace == Workspace::Split && !split_available;
        let full_script = workspace == Workspace::Script || compact_split;
        let script_pane = if full_script {
            available
        } else {
            minimum_script.min(available)
        };
        let map = if workspace == Workspace::Split && !compact_split {
            available - script_pane - 20.
        } else {
            available
        };
        // Script alone may rest a sheet on the desk; beside the map the paper is full-bleed.
        let grid = Grid::resolve(
            script_pane,
            Page::of(state),
            workspace == Workspace::Script && state.viewport.width >= COMPACT_WINDOW,
        );
        Self {
            map,
            script: grid.row(),
            script_pane,
            compact_split,
            split_available,
            grid,
            available,
        }
    }
}

pub(super) fn workspace(
    state: &Writer,
    surface: &surface::Surface<'_>,
) -> impl WidgetView<Writer> + use<> {
    let layout = Layout::resolve(state);
    let workspace = state.visible_workspace();
    let map = workspace.has_map() && !layout.compact_split;
    let script = workspace != Workspace::Map;
    let map_stack = indexed_stack((
        crate::map::panel(state),
        flex_col(()).dims((0.px(), 0.px())),
    ))
    .active(usize::from(!map));
    let script_stack = indexed_stack((
        flex_col((
            super::reading::page_controls(state, surface),
            named(
                "Script pane",
                sheet::frame(
                    state,
                    &layout,
                    super::reading::viewport::follow_reading(
                        state,
                        // The scroll area is the whole paper, so its scrollbar runs down the
                        // paper's edge, clear of the columns and their pad.
                        pane(
                            "Script",
                            portal(sheet::columns(&layout.grid, manuscript(state, surface)))
                                .constrain_horizontal(true),
                        )
                        .width(Dim::Stretch)
                        .prop(ReadingViewport::capture(state)),
                    ),
                ),
            )
            .flex(1.),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(space::SIBLINGS.px()),
        flex_col(()).dims((0.px(), 0.px())),
    ))
    .active(usize::from(!script));
    let left = state.config.writer.pane_side == WriterPaneSide::Left;
    let map_slot = if left { 2 } else { 0 };
    let script_slot = 2 - map_slot;
    let gap = if map && script { 20. } else { 0. };
    let widths = if left {
        [
            if script { layout.script_pane } else { 0. },
            gap,
            if map { layout.map } else { 0. },
        ]
    } else {
        [
            if map { layout.map } else { 0. },
            gap,
            if script { layout.script_pane } else { 0. },
        ]
    };
    let panes = grid((
        map_stack.grid_pos(map_slot, 0),
        script_stack.grid_pos(script_slot, 0),
    ))
    .columns(widths.map(|width| GridTrackSize::Fixed(width.px())))
    .rows([GridTrackSize::FRACTION]);
    let preview = state.trial.visible && !state.attention.is_focused();
    flex_col((
        retained(panes, !preview).flex(if preview { 0. } else { 1. }),
        retained(trial::panel(state), preview).flex(if preview { 1. } else { 0. }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(0.px())
    .width(layout.available.px())
}
pub(super) fn workspace_tabs(state: &Writer) -> impl WidgetView<Writer> + use<> {
    let layout = Layout::resolve(state);
    let split_available = layout.split_available;
    // A Split that cannot be honoured shows the Script it falls back to; the status line says why.
    let honoured = if layout.compact_split {
        Workspace::Script
    } else {
        state.map.workspace
    };
    let modes = segments(
        &state.palette,
        [
            ("Script", Workspace::Script),
            ("Map", Workspace::Map),
            // Disabled when the window is too narrow; the status line gives the reason.
            ("Split", Workspace::Split),
        ]
        .map(|(title, workspace)| {
            segment(
                state.ui_scale(),
                &state.palette,
                title,
                // While Preview fills the pane no workspace is showing, so none is chosen.
                honoured == workspace && !state.trial.visible,
                state.phase() != Phase::Writing
                    || state.settings_sheet()
                    || (workspace == Workspace::Split && !split_available)
                    || (workspace != Workspace::Script
                        && (state.navigation.busy() || state.work.busy())),
                move |state: &mut Writer| state.show_workspace(workspace),
            )
        }),
    );
    flex_row((modes, flex_col(()).flex(1.))).gap(0.px())
}
