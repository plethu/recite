use super::rows::{line, reply, transcript};
use super::*;
use crate::presentation::sheet_text::sheet_text;
use crate::presentation::{Sheet, revealed};
use recite_writer_model::{ConditionExpectedType, ConditionValue, EffectAck};
use xilem::masonry::properties;

pub(super) fn playback(
    state: &Writer,
    grid: &Grid,
    page: &PreviewPage,
    disabled: bool,
) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    const PAGE: usize = 16;
    let measure = grid.measure;
    let choice_pages = page.choices.len().div_ceil(PAGE).max(1);
    let choice_page = state.trial.choice_page.within(choice_pages);
    let effect_pages = page.effects.len().div_ceil(PAGE).max(1);
    let effect_page = state.trial.effect_page.within(effect_pages);
    let choices = page
        .choices
        .iter()
        .enumerate()
        .skip(choice_page.first_item(PAGE))
        .take(PAGE)
        .map(|(index, choice)| reply(state, grid, index, choice.text.clone(), disabled))
        .collect::<Vec<_>>();
    let effects = page
        .effects
        .iter()
        .skip(effect_page.first_item(PAGE))
        .take(PAGE)
        .map(|effect| paragraph(scale, captions::effect(effect), measure))
        .collect::<Vec<_>>();
    let shown = state.session.model().preview_transcript().len();
    flex_col((
        transcript(state, grid),
        // The current page in full ink, brought into view as each turn joins the transcript. A
        // stand-in prompt is no line: its numbered replies stand alone.
        (!page.ended && !page.text.is_empty() && !page.prompt).then(|| {
            revealed(
                shown,
                line(
                    state,
                    grid,
                    page.speaker.as_deref().map(|id| state.speaker_name(id)),
                    sheet_text(
                        page.text.clone(),
                        Sheet::Dialogue.size(Page::of(state)),
                        state.palette.ink,
                    )
                    .width(measure.px()),
                ),
            )
        }),
        prose_column(
            grid,
            flex_col((
                page.condition.as_ref().map(|request| {
                    flex_col((
                        paragraph(scale, captions::condition(request.query()), measure),
                        condition(state, request.query().expected_type(), disabled),
                    ))
                    .gap(space::SIBLINGS.px())
                }),
                flex_col(effects).gap(space::SIBLINGS.px()),
                (effect_pages > 1).then(|| {
                    flex_row((
                        text_button(scale, "Previous effect requests", |state: &mut Writer| {
                            state.trial.effect_page = state.trial.effect_page.previous()
                        })
                        .disabled(disabled || effect_page.is_first()),
                        label(scale, format!("{} of {effect_pages}", effect_page.number())),
                        text_button(scale, "Next effect requests", |state: &mut Writer| {
                            state.trial.effect_page = state.trial.effect_page.next()
                        })
                        .disabled(disabled || effect_page.is_last_of(effect_pages)),
                    ))
                    .gap(space::SIBLINGS.px())
                }),
                page.waiting_effect
                    .as_ref()
                    .map(|_| acknowledgement(scale, disabled)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::TEXT.px()),
        ),
        flex_col(choices)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(0.px()),
        (choice_pages > 1).then(|| {
            prose_column(
                grid,
                flex_row((
                    text_button(scale, "Previous preview choices", |state: &mut Writer| {
                        state.trial.choice_page = state.trial.choice_page.previous()
                    })
                    .disabled(disabled || choice_page.is_first()),
                    label(scale, format!("{} of {choice_pages}", choice_page.number())),
                    text_button(scale, "Next preview choices", |state: &mut Writer| {
                        state.trial.choice_page = state.trial.choice_page.next()
                    })
                    .disabled(disabled || choice_page.is_last_of(choice_pages)),
                ))
                .gap(space::SIBLINGS.px()),
            )
        }),
        page.ended.then(|| {
            prose_column(
                grid,
                flex_col((
                    print::meta(scale, "Conversation ended").color(state.palette.muted),
                    fixture::save(state, measure),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::TEXT.px()),
            )
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

fn acknowledgement(scale: f32, disabled: bool) -> impl WidgetView<Writer> + use<> {
    flex_row((
        text_button(scale, "Acknowledge effect", |state: &mut Writer| {
            let result = state.session.acknowledge_preview(EffectAck::Completed);
            state.report_trial_step(result);
        })
        .disabled(disabled),
        text_button(scale, "Report effect failure", |state: &mut Writer| {
            let result = state.session.acknowledge_preview(EffectAck::Failed {
                reason: "Simulated preview failure".into(),
            });
            state.report_trial_step(result);
        })
        .disabled(disabled),
    ))
    .gap(space::SIBLINGS.px())
}

fn condition(
    state: &Writer,
    expected: ConditionExpectedType,
    disabled: bool,
) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    match expected {
        ConditionExpectedType::Bool => Either::A(
            flex_row([true, false].map(|value| {
                text_button(
                    scale,
                    if value { "Use true" } else { "Use false" },
                    move |state: &mut Writer| {
                        let result = state.session.resolve_preview(ConditionValue::Bool(value));
                        state.report_trial_step(result);
                    },
                )
                .disabled(disabled)
            }))
            .gap(space::SIBLINGS.px()),
        ),
        ConditionExpectedType::Enum => Either::B(
            flex_row((
                sized_box(
                    text_input(
                        state.trial.enum_value.clone(),
                        |state: &mut Writer, value| state.trial.enum_value = value,
                    )
                    .disabled(disabled)
                    .prop(properties::AccessibleLabel::new("Condition enum value")),
                )
                .width(240.px()),
                text_button(scale, "Use value", |state: &mut Writer| {
                    let value =
                        ConditionValue::EnumVariant(state.trial.enum_value.trim().to_owned());
                    let result = state.session.resolve_preview(value);
                    state.report_trial_step(result);
                })
                .disabled(disabled || state.trial.enum_value.trim().is_empty()),
            ))
            .gap(space::SIBLINGS.px()),
        ),
    }
}
