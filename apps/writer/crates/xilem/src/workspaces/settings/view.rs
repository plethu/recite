use crate::WriterLayout;
use crate::presentation::print::section_heading;
use crate::presentation::space;
use crate::presentation::tokens::size;
use crate::presentation::{Type, Typeset};
mod preview;
use super::*;
use crate::{
    attention::{Pane, PaneEntry, Region},
    presentation::{label, paragraph, source_text, text_button},
};
use preview::preview;
use recite_writer_session::messages::{self, MsgId, format};
use recite_writer_session::project::settings::SettingsAction;
use xilem::{
    WidgetView,
    masonry::{
        core::ArcStr,
        kurbo::Axis,
        layout::AsUnit,
        properties::{AccessibleDescription, AccessibleLabel},
    },
    style::{Padding, Style},
    view::{CrossAxisAlignment, flex_col, flex_row, sized_box, text_input},
};

pub(in crate::workspaces) fn panel(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let reload = writer
        .project_settings()
        .is_some_and(Session::requires_reload);
    flex_col((
        crate::view::tool_head(writer, "Project settings", ()),
        writer.project_settings().map(|session| {
            paragraph(
                scale,
                format!("Manifest: {}", session.path().display()),
                writer.page_width(),
            )
        }),
        (!reload).then(|| saves(writer)),
        section(scale, "Edit as TOML"),
        (!reload).then(|| {
            paragraph(
                scale,
                "Edit a TOML draft in your IDE, then import a validated review before applying.",
                writer.page_width(),
            )
        }),
        state(writer),
        reload.then(|| baseline(writer)),
        (reload || !writer.workspaces.settings.naming_release).then(|| feedback(writer)),
        actions(writer),
        import(writer),
        preview(writer),
        (!reload).then(|| baseline(writer)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
    .prop(Region(Some(Pane::Settings)))
}
/// A section's heading, set apart from the section above it.
fn section<T: Into<ArcStr>>(scale: f32, text: T) -> impl WidgetView<Writer> + use<T> {
    sized_box(section_heading(scale, text.into()))
        .padding(Padding::top((space::REGIONS - space::TEXT).px()))
}
/// Whether an imported draft waits to be applied. Naming a release is reviewed in its own section.
fn draft_reviewed(session: &Session) -> bool {
    session.reviewed_source().is_some() && session.reviewed_release().is_none()
}
fn state(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    let session = writer.project_settings()?;
    let message = if session.requires_reload() {
        "Saved settings need confirmation. Inspect the manifest, then Reload saved settings."
    } else if draft_reviewed(session) {
        "3 · Review ready. Apply writes these exact contents; another Import replaces the review."
    } else if session.artifact().is_some() {
        "2 · Open the exported draft in your editor, then Import it for review."
    } else {
        "1 · Export a separate draft to begin. The saved manifest stays unchanged until Apply."
    };
    Some(paragraph(writer.ui_scale(), message, writer.page_width()))
}
fn actions(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let blocked = writer.project_action_blocked();
    let session = writer.project_settings();
    let busy = session.is_some_and(Session::busy);
    let reload = session.is_some_and(Session::requires_reload);
    let reviewed = session.is_some_and(draft_reviewed);
    let scale = writer.ui_scale();
    flex_col((
        flex_row((
            (!reviewed).then(|| {
                text_button(scale, "Export settings draft", |writer: &mut Writer| {
                    writer.project_settings_action(SettingsAction::ExportDraft)
                })
                .disabled(blocked || session.is_none())
            }),
            (!reviewed && writer.workspaces.settings.artifact.is_some()).then(|| {
                text_button(
                    scale,
                    "Open settings draft in editor",
                    Writer::open_settings_draft,
                )
                .disabled(
                    blocked
                        || writer.external.busy()
                        || writer.workspaces.settings.artifact.is_none(),
                )
            }),
            (reviewed && !reload).then(|| {
                text_button(
                    scale,
                    "Apply reviewed settings",
                    Writer::apply_project_settings,
                )
                .disabled(blocked)
            }),
        ))
        .direction(if writer.page_width() < 600. * f64::from(scale) {
            Axis::Vertical
        } else {
            Axis::Horizontal
        })
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
        busy.then(|| {
            text_button(
                scale,
                "Cancel settings action",
                Writer::cancel_project_settings,
            )
        }),
        writer
            .session
            .project()
            .filter(|project| project.files().configuration_refresh_required())
            .map(|_| {
                text_button(
                    scale,
                    "Retry settings analysis refresh",
                    Writer::refresh_project_context,
                )
                .disabled(blocked)
            }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
fn baseline(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let blocked = writer.project_action_blocked();
    let session = writer.project_settings();
    flex_col((
        section(scale, "Saved manifest and recovery"),
        flex_row((
            text_button(
                scale,
                "Open saved manifest in editor",
                Writer::open_project_manifest,
            )
            .disabled(blocked || writer.external.busy() || session.is_none()),
            text_button(scale, "Reload saved settings", |writer: &mut Writer| {
                writer.project_settings_action(SettingsAction::Reload)
            })
            .disabled(blocked || session.is_none()),
        ))
        .direction(if writer.page_width() < 600. * f64::from(scale) {
            Axis::Vertical
        } else {
            Axis::Horizontal
        })
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
    .prop(PaneEntry(session.is_some_and(Session::requires_reload)))
}
fn import(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let panel = &writer.workspaces.settings;
    let blocked = writer.project_action_blocked();
    let scale = writer.ui_scale();
    flex_col((
        label(scale, "Settings draft path"),
        text_input(panel.import.clone(), |writer: &mut Writer, path| {
            writer.workspaces.settings.set_import_path(path)
        })
        .placeholder("Path to the edited TOML draft")
        .typeset(Type::Body, scale)
        .disabled(blocked)
        .width(writer.page_width().px())
        .prop(AccessibleLabel::new("Settings draft path")),
        text_button(
            scale,
            "Import settings draft",
            Writer::import_project_settings,
        )
        .disabled(blocked || panel.import_path().is_empty()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
}
/// Names the release players' saves are compared with, or offers to.
fn saves(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let panel = &writer.workspaces.settings;
    let blocked = writer.project_action_blocked();
    let scale = writer.ui_scale();
    let field = messages::text(MsgId::WriterReleaseField);
    let help = messages::text(MsgId::WriterReleaseHelp);
    let measure = writer.page_width().min(size::MEASURE);
    let reviewed = writer
        .project_settings()
        .and_then(Session::reviewed_release)
        .map(|review| {
            (
                paragraph(
                    scale,
                    format(
                        MsgId::WriterReleaseChange,
                        [("release", review.release.as_str())],
                    ),
                    measure,
                ),
                sized_box(source_text(14. * scale, review.added.clone()))
                    .width(measure.px())
                    .padding(space::TEXT.px())
                    .background_color(writer.palette.inset),
                text_button(
                    scale,
                    messages::text(MsgId::WriterReleaseApply),
                    Writer::apply_project_settings,
                )
                .disabled(blocked),
            )
        });
    flex_col((
        section(scale, messages::text(MsgId::WriterReleaseHeading)),
        paragraph(
            scale,
            match writer.saves_baseline() {
                Some(release) => format(MsgId::WriterReleaseSet, [("release", release)]),
                None => messages::text(MsgId::WriterReleaseOffer),
            },
            measure,
        ),
        label(scale, field.clone()),
        paragraph(scale, help.clone(), measure),
        text_input(panel.release.clone(), |writer: &mut Writer, release| {
            writer.workspaces.settings.set_release(release)
        })
        .typeset(Type::Body, scale)
        .disabled(blocked)
        .width(measure.px())
        .prop(AccessibleLabel::new(field))
        .prop(AccessibleDescription {
            description: Some(help.into()),
        }),
        text_button(
            scale,
            messages::text(MsgId::WriterReleaseReview),
            Writer::compare_saves_with_release,
        )
        .disabled(blocked || panel.release().is_empty()),
        panel.naming_release.then(|| feedback(writer)),
        reviewed,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::SIBLINGS.px())
    .prop(PaneEntry(true))
}
fn feedback(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    let panel = &writer.workspaces.settings;
    let page = panel.feedback.get(panel.feedback_page)?;
    Some(
        flex_col((
            paragraph(
                writer.ui_scale(),
                page.clone(),
                writer.page_width().min(size::MEASURE),
            ),
            (panel.feedback.len() > 1).then(|| {
                flex_row((
                    text_button(
                        writer.ui_scale(),
                        "Previous settings report",
                        |writer: &mut Writer| {
                            writer.workspaces.settings.feedback_page =
                                writer.workspaces.settings.feedback_page.saturating_sub(1)
                        },
                    )
                    .disabled(panel.feedback_page == 0),
                    text_button(
                        writer.ui_scale(),
                        "More settings report",
                        |writer: &mut Writer| writer.workspaces.settings.feedback_page += 1,
                    )
                    .disabled(panel.feedback_page + 1 >= panel.feedback.len()),
                ))
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px()),
    )
}
