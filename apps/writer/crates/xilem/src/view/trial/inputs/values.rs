use super::*;
use crate::attention::{EntryContext, PaneEntry};
use crate::presentation::control_style::{ControlStyle, styled};
use crate::presentation::marks::{GLYPH, wedge_glyph};
use crate::presentation::print::{self, section_heading};
use crate::presentation::space;
use crate::presentation::{Type, Typeset};
use crate::trial::VALUE_PAGE;
use recite_core::ast::{InterpolationBinding, InterpolationType};
use recite_writer_session::preview::parse_value;
use xilem::masonry::core::ArcStr;

pub(super) fn values(
    state: &Writer,
    disabled: bool,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let scale = state.ui_scale();
    let settings = &state.trial.settings;
    let bindings = state.session.model().document().preview_bindings();
    let pages = bindings.len().div_ceil(VALUE_PAGE).max(1);
    let page = settings.binding_page.min(pages - 1);
    let fields = bindings
        .iter()
        .skip(page * VALUE_PAGE)
        .take(VALUE_PAGE)
        .map(|binding| {
            keyed(
                (binding.value.clone(), binding.value_type),
                flex_col((field(state, binding, disabled, width),))
                    .prop(PaneEntry(
                        state.configuring_trial() && settings.review.targets(binding),
                    ))
                    .prop(EntryContext(true)),
            )
        })
        .collect::<Vec<_>>();
    flex_col((
        (!bindings.is_empty()).then(|| section_heading(scale, "Interpolation values")),
        flex_col(fields)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::TEXT.px()),
        (pages > 1).then(|| {
            flex_col((
                label(scale, format!("Value page {} of {pages}", page + 1)),
                text_button(
                    scale,
                    "Previous preview values",
                    move |state: &mut Writer| {
                        state.trial.settings.binding_page = page.saturating_sub(1)
                    },
                )
                .disabled(disabled || page == 0),
                text_button(scale, "More preview values", move |state: &mut Writer| {
                    state.trial.settings.binding_page = page + 1
                })
                .disabled(disabled || page + 1 >= pages),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px())
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

fn field(
    state: &Writer,
    binding: &InterpolationBinding,
    disabled: bool,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let name = binding.value.trim_start_matches('$').to_owned();
    let value = state
        .trial
        .settings
        .values
        .get(&name)
        .cloned()
        .unwrap_or_default();
    if binding.value_type == InterpolationType::Boolean {
        Either::A(
            checkbox(
                format!("Preview value: {name}"),
                value == "true",
                move |state: &mut Writer, value| {
                    state
                        .trial
                        .settings
                        .values
                        .insert(name.clone(), value.to_string());
                },
            )
            .typeset(Type::Body, state.ui_scale())
            .disabled(disabled),
        )
    } else {
        let kind = match binding.value_type {
            InterpolationType::String => "text",
            InterpolationType::Integer => "whole number",
            InterpolationType::Float => "finite number",
            InterpolationType::Boolean => "true or false",
        };
        let invalid = (!value.is_empty() || state.trial.settings.review.targets(binding))
            && binding.value_type != InterpolationType::String
            && parse_value(binding.value_type, &value).is_err();
        let scale = state.ui_scale();
        let caption = format!("Preview value: {name}");
        let error = invalid.then(|| ArcStr::from(format!("Enter a {kind}.")));
        let input = styled(
            if invalid {
                ControlStyle::InvalidField
            } else {
                ControlStyle::Field
            },
            text_input(value, move |state: &mut Writer, value| {
                state.trial.settings.values.insert(name.clone(), value);
            })
            .typeset(Type::Body, scale)
            .disabled(disabled)
            .prop(properties::AccessibleLabel::new(caption))
            .prop(properties::AccessibleDescription {
                description: error.clone(),
            })
            .prop(properties::AccessibleInvalid::new(error.is_some())),
        );
        Either::B(
            flex_col((
                label(scale, format!("{} · {kind}", binding.value)),
                sized_box(input).width(width.px()),
                // The refusal in the error ink after the error sign, as a refused name reads.
                error.map(|error| {
                    flex_row((
                        wedge_glyph(GLYPH * f64::from(scale), state.palette.error),
                        print::caption(scale, format!("Error: {error}")).color(state.palette.error),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(space::UNIT.px())
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        )
    }
}
