//! The shared import and export slip, with a report that remains available during retry.
mod report;

use super::{App, keyboard::DefaultFocus, keyboard::ModalSurface};
use crate::presentation::{
    Type, Typeset,
    control_style::{ControlStyle, styled},
    group::{dialog, named, status},
    material::backdrop,
    pane, paragraph, print,
    slip::slip,
    space,
};
use recite_writer_app::{
    conversion::{Direction, Format, Outcome, Readiness},
    shell::conversion::{Choice, Conversion, Step},
};
use recite_writer_session::messages::{MsgId, text};
use xilem::{
    AnyWidgetView, WidgetView,
    masonry::{
        layout::{AsUnit, Dim, UnitPoint},
        properties::AccessibleLabel,
    },
    style::{Padding, Style},
    views::{
        CrossAxisAlignment, FlexExt, FlexSpacer, flex_col, flex_row, portal, sized_box, text_input,
        zstack,
    },
};

pub(super) fn layer(app: &App) -> Box<AnyWidgetView<App>> {
    Box::new(
        zstack((app.conversion.as_ref().map(|flow| {
            let scale = crate::presentation::scale(&app.preferences.config.writer);
            let width = (700. * f64::from(scale)).min(app.viewport.width - 2. * space::GROUPS);
            let top = space::GROUPS + space::KINDS;
            let preferred = match &flow.step {
                Step::Choose | Step::Confirm(_) => 330.,
                Step::Review(review) if review.findings.is_empty() => 365.,
                Step::Review(_) | Step::Complete { .. } => 480.,
            };
            let height =
                (app.viewport.height - top - space::GROUPS).min(preferred * f64::from(scale));
            let title = match flow.direction {
                Direction::Import => "Import from another tool",
                Direction::Export => "Export project",
            };
            let sheet = sized_box(
                flex_col((
                    flex_row((
                        print::page_heading(scale, title).flex(1.),
                        print::action(
                            scale,
                            if matches!(flow.step, Step::Complete { .. }) {
                                "Close"
                            } else {
                                "Cancel"
                            },
                            !flow.can_cancel(),
                            |app: &mut App| app.cancel_conversion(),
                        )
                        .prop(DefaultFocus(true)),
                    ))
                    .gap(space::SIBLINGS.px()),
                    pane(
                        "Conversion details",
                        portal(content(
                            flow,
                            scale,
                            width - 2. * space::KINDS - space::GROUPS,
                        ))
                        .constrain_horizontal(true),
                    )
                    .flex(1.),
                    footer(app, flow, scale),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(space::TEXT.px()),
            )
            .padding(space::KINDS.px())
            .dims((width.px(), height.px()))
            .prop(ModalSurface(true));
            backdrop(
                app.theme.palette.backdrop,
                app.theme.screen.clone(),
                zstack((sized_box(dialog(title, slip(&app.theme.palette, sheet)))
                    .padding(Padding::top(top.px())),))
                .alignment(UnitPoint::TOP)
                .dims(Dim::Stretch),
            )
        }),))
        .dims(Dim::Stretch),
    )
}

fn content(flow: &Conversion, scale: f32, width: f64) -> impl WidgetView<App> + use<> {
    let source = flow
        .source
        .as_ref()
        .filter(|_| !matches!(flow.step, Step::Choose) || flow.direction == Direction::Export);
    let notice = flow
        .status()
        .map(|text| status(text.to_owned(), paragraph(scale, text.to_owned(), width)));
    let confirm = match flow.step {
        Step::Confirm(format) => Some(confirm_format(flow, format, scale, width)),
        _ => None,
    };
    let completed = match &flow.step {
        Step::Complete { path, review } => {
            let heading = match flow.direction {
                Direction::Import if review.readiness() == Some(Readiness::NeedsRepair) => {
                    text(MsgId::WriterImportSavedForRepair)
                }
                Direction::Import => "Imported project".to_owned(),
                Direction::Export => "Exported project".to_owned(),
            };
            Some(status(
                heading.clone(),
                flex_col((
                    print::section_heading(scale, heading),
                    paragraph(scale, path.display().to_string(), width),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::UNIT.px()),
            ))
        }
        _ => None,
    };
    flex_col((
        notice,
        source.map(|path| {
            flex_col((
                crate::presentation::label(scale, "Source"),
                paragraph(scale, path.display().to_string(), width),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::UNIT.px())
        }),
        matches!(flow.step, Step::Choose).then(|| formats(flow, scale, width)),
        confirm,
        completed,
        flow.review()
            .map(|review| report::report(flow, review, scale, width)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

fn confirm_format(
    flow: &Conversion,
    format: Format,
    scale: f32,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let mapping = format.accepts_mapping().then(|| {
        flex_col((
            paragraph(scale, "Flat JSON records and CSV require a field mapping. Recite JSON projects bring their own fields.", width),
            path_field(scale, "Field mapping JSON", "Enter the field mapping file path", flow.mapping.clone(), flow.busy(), |app, path| app.edit_conversion_mapping(path)),
        )).cross_axis_alignment(CrossAxisAlignment::Stretch).gap(space::UNIT.px())
    });
    flex_col((
        print::section_heading(scale, format!("Source format · {}", format.label())),
        paragraph(
            scale,
            "Confirm the format to see what the conversion will keep or change.",
            width,
        ),
        mapping,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::UNIT.px())
}

fn formats(flow: &Conversion, scale: f32, width: f64) -> impl WidgetView<App> + use<> {
    let importing = flow.direction == Direction::Import;
    let options = if importing {
        &Format::IMPORT[..]
    } else {
        &Format::PROJECT[..]
    };
    flex_col((
        paragraph(
            scale,
            if importing {
                "Choose a source file or project folder."
            } else {
                "Choose a format to preview an export of the project saved on disk."
            },
            width,
        ),
        importing.then(|| {
            path_field(
                scale,
                "Source file or folder",
                "Enter a path",
                flow.source_text.clone(),
                flow.busy(),
                |app, path| app.edit_conversion_source(path),
            )
        }),
        importing.then(|| {
            flex_row((
                print::action(scale, "Choose file…", flow.busy(), |app: &mut App| {
                    app.choose_conversion_input(Choice::File)
                }),
                print::action(scale, "Choose folder…", flow.busy(), |app: &mut App| {
                    app.choose_conversion_input(Choice::Folder)
                }),
                print::action(
                    scale,
                    "Detect format",
                    flow.busy() || flow.source_text.trim().is_empty(),
                    |app: &mut App| app.detect_conversion_format(),
                ),
            ))
            .gap(space::SIBLINGS.px())
        }),
        (flow.source.is_some() && !flow.busy()).then(|| {
            named(
                "Conversion format",
                flex_col(
                    options
                        .iter()
                        .copied()
                        .map(|format| {
                            print::action(scale, format.label(), false, move |app: &mut App| {
                                if importing {
                                    app.select_import_format(format);
                                } else {
                                    app.preview_conversion(format);
                                }
                            })
                        })
                        .collect::<Vec<_>>(),
                )
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::UNIT.px()),
            )
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(space::SIBLINGS.px())
    .width(width.px())
}

fn footer(app: &App, flow: &Conversion, scale: f32) -> impl WidgetView<App> + use<> {
    let palette = &app.theme.palette;
    let confirm = match (&flow.step, flow.direction) {
        (Step::Review(review), Direction::Import)
            if review.readiness() == Some(Readiness::NeedsRepair) =>
        {
            text(MsgId::WriterImportSaveForRepair)
        }
        (Step::Review(review), Direction::Import) if review.outcome == Outcome::Partial => {
            "Import with reported changes".to_owned()
        }
        (Step::Review(review), Direction::Export) if review.outcome == Outcome::Partial => {
            "Export with reported changes".to_owned()
        }
        (_, Direction::Import) => "Import to new folder".to_owned(),
        (_, Direction::Export) => "Export to new folder".to_owned(),
    };
    flex_col((
        matches!(&flow.step, Step::Review(review) if review.outcome != Outcome::Invalid).then(
            || {
                path_field(
                    scale,
                    "New destination folder",
                    "Enter a new folder path",
                    flow.destination.clone(),
                    flow.busy(),
                    |app, path| app.edit_conversion_destination(path),
                )
            },
        ),
        flex_row((
            matches!(flow.step, Step::Confirm(_) | Step::Review(_)).then(|| {
                print::action(scale, "Change format", flow.busy(), |app: &mut App| {
                    app.change_conversion_format()
                })
            }),
            FlexSpacer::Flex(1.),
            match &flow.step {
                Step::Review(review) if review.outcome == Outcome::Invalid => {
                    let format = review.format;
                    Some(print::primary_action(
                        scale,
                        "Preview again",
                        palette,
                        flow.busy(),
                        move |app: &mut App| app.preview_conversion(format),
                    ))
                }
                _ => None,
            },
            match &flow.step {
                Step::Confirm(format) => {
                    let format = *format;
                    Some(print::primary_action(
                        scale,
                        "Preview conversion",
                        palette,
                        flow.busy(),
                        move |app: &mut App| app.preview_conversion(format),
                    ))
                }
                _ => None,
            },
            matches!(&flow.step, Step::Review(review) if review.outcome != Outcome::Invalid).then(
                || {
                    print::primary_action(
                        scale,
                        confirm,
                        palette,
                        !flow.can_write(),
                        |app: &mut App| app.confirm_conversion(),
                    )
                },
            ),
            matches!(
                (&flow.step, flow.direction),
                (Step::Complete { .. }, Direction::Import)
            )
            .then(|| {
                print::primary_action(
                    scale,
                    "Open imported project",
                    palette,
                    false,
                    |app: &mut App| app.open_imported_project(),
                )
            }),
        ))
        .gap(space::SIBLINGS.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(space::SIBLINGS.px())
}

fn path_field(
    scale: f32,
    name: &'static str,
    placeholder: &'static str,
    value: String,
    busy: bool,
    callback: impl Fn(&mut App, String) + Send + Sync + 'static,
) -> impl WidgetView<App> {
    flex_col((
        crate::presentation::label(scale, name),
        styled(
            ControlStyle::DeskField,
            text_input(value, callback)
                .placeholder(placeholder)
                .typeset(Type::Body, scale)
                .disabled(busy)
                .prop(AccessibleLabel::new(name))
                .width(Dim::Stretch),
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(space::UNIT.px())
}

#[cfg(test)]
mod tests;
