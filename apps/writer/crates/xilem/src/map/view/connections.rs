//! Bounded, accessible incident-link lists compose below the map canvas.
use super::*;
use crate::map::connections::Direction;
use crate::presentation::control_style::{ControlStyle, styled};
use crate::presentation::disclosure;
use crate::presentation::pane;
use crate::presentation::space;
use xilem::views::button;
use xilem::views::portal;

pub(super) fn panel(state: &Writer, scene: &Scene) -> impl WidgetView<Writer> + use<> {
    flex_col((
        styled(
            ControlStyle::Action,
            button(
                disclosure(
                    state.ui_scale(),
                    scene.connections.expanded,
                    state.palette.ink,
                    label(
                        state.ui_scale(),
                        format!(
                            "Connections · {}",
                            scene
                                .selected
                                .as_deref()
                                .map(ToString::to_string)
                                .unwrap_or_default()
                        ),
                    ),
                ),
                |state: &mut Writer| {
                    if let Some(scene) = state.map_scene_mut() {
                        scene.connections.expanded.toggle();
                    }
                },
            )
            .expanded(scene.connections.expanded),
        ),
        scene.connections.expanded.then(|| {
            pane(
                "Connections",
                portal(
                    flex_col((
                        connection_list(state, scene, Direction::Outgoing),
                        connection_list(state, scene, Direction::Incoming),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .gap(space::TEXT.px()),
                )
                .constrain_horizontal(true),
            )
            .height((120. * f64::from(state.ui_scale())).px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::UNIT.px())
}
fn connection_list(
    state: &Writer,
    scene: &Scene,
    direction: Direction,
) -> impl WidgetView<Writer> + use<> {
    const PAGE: usize = 4;
    let list = scene.connections.list(direction);
    let links = &list.links;
    let page = list.page;
    let heading = direction.label();
    let pages = links.len().div_ceil(PAGE).max(1);
    let page = page.within(pages);
    let rows = links
        .iter()
        .skip(page.first_item(PAGE))
        .take(PAGE)
        .map(|index| {
            let link = scene.projection.graph.link(*index);
            let target = direction.target(link);
            let id = target.to_owned();
            sized_box(
                xilem::views::button(
                    label(
                        state.ui_scale(),
                        format!(
                            "{} to {} · {}{}{}",
                            link.origin,
                            link.destination,
                            link.label,
                            if link.conditional {
                                " · conditional"
                            } else {
                                ""
                            },
                            if link.returning { " · return" } else { "" }
                        ),
                    )
                    .prop(properties::LineBreaking::WordWrap),
                    move |state: &mut Writer| state.focus_map_beat(id.clone()),
                )
                .disabled(
                    !scene.projection.graph.ids.contains_key(target)
                        || !scene
                            .projection
                            .is_current(state.session.model().document())
                        || state.phase() != crate::Phase::Writing,
                ),
            )
            .width(
                workspace::Layout::resolve(state)
                    .map
                    .min(640. * f64::from(state.ui_scale()))
                    .px(),
            )
        })
        .collect::<Vec<_>>();
    flex_col((
        label(state.ui_scale(), format!("{heading} · {}", links.len())),
        flex_col(rows)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        links.is_empty().then(|| label(state.ui_scale(), "None")),
        (pages > 1).then(|| {
            flex_row((
                text_button(
                    state.ui_scale(),
                    format!("Previous {heading} connections"),
                    move |state: &mut Writer| {
                        if let Some(scene) = state.map_scene_mut() {
                            scene.connections.list_mut(direction).page = page.previous();
                        }
                    },
                )
                .disabled(page.is_first()),
                text_button(
                    state.ui_scale(),
                    format!("Next {heading} connections"),
                    move |state: &mut Writer| {
                        if let Some(scene) = state.map_scene_mut() {
                            scene.connections.list_mut(direction).page = page.next().within(pages);
                        }
                    },
                )
                .disabled(page.is_last_of(pages)),
            ))
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
