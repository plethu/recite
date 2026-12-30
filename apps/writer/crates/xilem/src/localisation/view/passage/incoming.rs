use super::*;
use crate::presentation::disclosure;
use crate::presentation::space;
use xilem::views::button;
pub(super) fn incoming(
    writer: &Writer,
    beat: &beat::Beat,
) -> Option<impl WidgetView<Writer> + use<>> {
    let incoming = &beat.incoming;
    if incoming.links.is_empty() {
        return None;
    }
    let scale = writer.ui_scale();
    let blocked = writer.project_action_blocked();
    let links = incoming
        .links
        .iter()
        .skip(incoming.page.first_item(4))
        .take(4)
        .map(|link| {
            let origin = link.origin.clone();
            button(
                label(
                    scale,
                    format!(
                        "{} → {}",
                        origin,
                        link.label.chars().take(160).collect::<String>()
                    ),
                )
                .prop(LineBreaking::WordWrap)
                .width((width(writer) - 24.).max(80.).px()),
                move |writer: &mut Writer| writer.inspect(origin.clone()),
            )
            .disabled(blocked)
        })
        .collect::<Vec<_>>();
    Some(
        flex_col((
            button(
                disclosure(
                    scale,
                    incoming.expanded,
                    writer.palette.ink,
                    label(
                        scale,
                        format!("Incoming prompts ({})", incoming.links.len()),
                    ),
                ),
                |writer: &mut Writer| {
                    if let Some(beat) = &mut writer.localisation.passage {
                        beat.incoming.expanded.toggle();
                    }
                },
            )
            .expanded(incoming.expanded),
            incoming.expanded.then(|| {
                flex_col((
                    flex_col(links)
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(space::SIBLINGS.px()),
                    (incoming.links.len() > 4).then(|| {
                        flex_row((
                            text_button(
                                scale,
                                "Previous incoming prompts",
                                |writer: &mut Writer| {
                                    if let Some(beat) = &mut writer.localisation.passage {
                                        beat.incoming.page = beat.incoming.page.previous();
                                    }
                                },
                            )
                            .disabled(incoming.page.is_first()),
                            text_button(scale, "More incoming prompts", |writer: &mut Writer| {
                                if let Some(beat) = &mut writer.localisation.passage {
                                    beat.incoming.page = beat
                                        .incoming
                                        .page
                                        .next()
                                        .within(beat.incoming.links.len().div_ceil(4));
                                }
                            })
                            .disabled(incoming.page.is_last_of(incoming.links.len().div_ceil(4))),
                        ))
                        .gap(space::SIBLINGS.px())
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::SIBLINGS.px())
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
    )
}
