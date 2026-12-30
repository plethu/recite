use super::{Phase, Writer, keyed::keyed};
use crate::WriterLayout;
use crate::presentation::sheet_head::{Close, Layout, sheet_head};
use crate::presentation::space;
use crate::presentation::tokens::breakpoint;
use crate::presentation::{label, paragraph, prose, text_button};
use recite_writer_model::View;
use xilem::core::{one_of::Either, views::fork};
use xilem::masonry::core;
use xilem::masonry::layout::AsUnit;
use xilem::masonry::widgets;
use xilem::style::{Padding, Style};
use xilem::views::{
    CrossAxisAlignment, FlexExt, flex_col, flex_row, indexed_stack, sized_box, text_input,
};
use xilem::{WidgetView, style::InsertNewline};

mod manuscript;
use recite_writer_app::reading::surface;
pub(super) mod workspace;
use workspace::workspace;
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Manuscript(pub bool);
impl core::UsesProperty<Manuscript> for widgets::TextInput {}
impl core::Property for Manuscript {
    fn static_default() -> &'static Self {
        static OTHER: Manuscript = Manuscript(false);
        &OTHER
    }
}
mod navigation;
mod reading;
use manuscript::manuscript;
pub(crate) use reading::SelectedBeat;
pub(crate) use reading::viewport::ReadingViewport;
mod trial;
use navigation::navigation;
mod document_actions;
mod source_repair;
use document_actions::recovery_copy;
mod frame;
pub(crate) mod reference;
mod status_line;
mod toolbar;

fn retained<V: WidgetView<Writer>>(child: V, visible: bool) -> impl WidgetView<Writer> {
    indexed_stack((child, flex_col(()).dims((0.px(), 0.px())))).active(usize::from(!visible))
}

pub(super) fn writer(state: &Writer) -> impl WidgetView<Writer, Widget: Sized> + use<> {
    let surface = surface::Surface::resolve(state);
    let content = flex_col((
        crate::workspaces::recovery(state),
        crate::notices::panel(state),
        (state.session.checked_out() && !state.localisation.working()).then(|| {
            text_button(
                state.ui_scale(),
                "Cancel project action",
                Writer::cancel_project_action,
            )
        }),
        state.localisation.working().then(|| {
            text_button(
                state.ui_scale(),
                "Cancel catalogue action",
                Writer::cancel_catalogue_action,
            )
        }),
        editor_status(state),
        state.navigation.busy().then(|| {
            text_button(
                state.ui_scale(),
                "Cancel pending action",
                Writer::cancel_navigation,
            )
        }),
        recovery_copy(state),
        state
            .declaration_session()
            .is_some_and(|session| session.generation_active())
            .then(|| {
                text_button(
                    state.ui_scale(),
                    "Cancel schema generation",
                    Writer::cancel_schema_generation,
                )
            }),
        xilem::views::indexed_stack((
            workspace(state, &surface).boxed(),
            crate::workspaces::panel(state).boxed(),
        ))
        .active(usize::from(
            state.workspaces.screen != crate::workspaces::Screen::Write,
        ))
        .flex(1.),
        recovery_failure(state),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::KINDS.px());
    fork(
        xilem::views::resize_observer(
            |state: &mut Writer, size| state.viewport.height = size.height,
            frame::frame(
                state,
                content.padding(
                    if state.workspaces.screen == crate::workspaces::Screen::Write {
                        Padding {
                            bottom: 0.px(),
                            ..Padding::all(space::KINDS.px())
                        }
                    } else {
                        workspace::sheet::page_padding(state)
                    },
                ),
            ),
        ),
        (
            crate::trial::worker(),
            crate::editor_work::worker(),
            crate::external_editor::worker(),
            crate::navigation::worker(),
            crate::workspaces::worker(),
            crate::workspaces::jobs(state),
            crate::notices::worker(),
            crate::prose::worker(),
            crate::checks::translations(),
            crate::checks::save_impact(),
        ),
    )
}
fn editor_status(state: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    (state.external.busy() || state.work.preparing_editor()).then(|| {
        let message = state
            .external
            .path()
            .map(|path| {
                let path = state
                    .session
                    .project()
                    .and_then(|project| path.strip_prefix(project.root()).ok())
                    .unwrap_or(path);
                format!(
                    "Editor request active for {}. You can keep writing.",
                    path.display()
                )
            })
            .unwrap_or_else(|| {
                "Preparing accepted source for your editor. You can keep writing.".into()
            });
        flex_col((
            paragraph(
                state.ui_scale(),
                message,
                state.script_width() + state.navigation_width() + 20.,
            ),
            text_button(
                state.ui_scale(),
                "Cancel editor launch",
                Writer::cancel_editor_launch,
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::SIBLINGS.px())
    })
}
fn recovery_failure(state: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    if state.session.recovery_reason().is_some() {
        return None;
    }
    state
        .session
        .project()
        .and_then(|project| {
            project
                .sessions()
                .find_map(|session| session.recovery_error())
        })
        .map(|error| {
            label(
                state.ui_scale(),
                format!("Recovery failed: {error}. Save or keep the window open."),
            )
        })
}

/// A tool or Localise sheet's head for the open document: `title`, `actions`, and the close icon
/// back to writing.
pub(crate) fn tool_head<
    T: Into<core::ArcStr>,
    A: xilem::views::FlexSequence<Writer> + Send + Sync,
>(
    state: &Writer,
    title: T,
    actions: A,
) -> impl WidgetView<Writer, Widget = widgets::Flex> + use<T, A> {
    captioned_head(
        state,
        (title, None, actions),
        ("Return to writing", Writer::return_to_writing),
    )
}

/// A sheet head with a muted `caption` under its title and a close icon named for where its
/// `close` action returns.
pub(crate) fn captioned_head<
    T: Into<core::ArcStr>,
    A: xilem::views::FlexSequence<Writer> + Send + Sync,
>(
    state: &Writer,
    (title, caption, actions): (T, Option<core::ArcStr>, A),
    (name, close): (&'static str, fn(&mut Writer)),
) -> impl WidgetView<Writer, Widget = widgets::Flex> + use<T, A> {
    let scale = state.ui_scale();
    sheet_head(
        Layout {
            scale,
            // Narrower than this, the sheet's actions take a row under its title.
            stacked: state.page_width() < breakpoint::SHEET_ROW * f64::from(scale),
        },
        &state.palette,
        (title, caption, actions),
        Close {
            name,
            disabled: state.phase() != Phase::Writing,
            action: close,
            link: Writer::copy_link,
        },
    )
}
