//! Native focus moves through RenderRoot's safe API; mounted fields retain their identities.
use super::*;
use crate::app::keyboard::CommandGeneration;
use crate::app::keyboard::{Action, DefaultFocus, Invocation, PickerAnchor};
use crate::app::picker;
use crate::attention::{EditRequest, EditingTarget, Pane};
use crate::localisation::{TranslationField, TranslationTarget};
use crate::presentation::marks::Wedge;
use crate::rules::view;
use recite_writer_app::trial::InputsAnchor;
use xilem::masonry::accesskit;
use xilem::masonry::core::{Widget, WidgetRef};
use xilem::masonry::widgets::{Button, TextInput};

mod targets;
pub(super) use targets::renames;
pub(crate) use targets::slip_anchor;
use targets::{
    default_focus, fallback_focus, find, first_wedge, marked, modal_return_focus, outside_modal,
    place_picker, return_focus, returns_focus, slip_head, slip_host,
};

#[derive(Clone, Default, PartialEq)]
pub(super) enum Kind {
    #[default]
    Other,
    Manuscript,
    Translation(TranslationTarget),
    Query,
    ActiveResult,
    ProjectForm,
    Text,
}
#[derive(Default)]
pub(super) struct Focus {
    picker: bool,
    /// The modal surface over the document, and once it has taken focus, the control to return
    /// to when it closes.
    modal: Option<Modal>,
    modal_return: Option<Option<WidgetId>>,
    /// The modal's default control that focus last went to.
    modal_default: Option<WidgetId>,
    /// The last request to focus the first problem, and whether it waits for its wedge to mount.
    problem: u64,
    problem_pending: bool,
    picker_instance: Option<picker::PickerInstance>,
    return_to: Option<WidgetId>,
    last: Option<WidgetId>,
    field: Option<(WidgetId, CommandGeneration, Kind)>,
    revealed: Option<CommandGeneration>,
    editing: Option<EditingTarget>,
    edit_request: Option<EditRequest>,
    /// Where an inline rename's slip was last told to hang.
    rename_slip: Option<(u32, u32)>,
    /// What the inputs slip was last told of its surroundings.
    inputs_slip: Option<InputsAnchor>,
    /// The open inputs slip was just placed somewhere new, so its focused value is shown again.
    inputs_moved: bool,
    /// Whether a control held focus after the last pass.
    held: bool,
    /// Focus went missing and nothing could take it yet, as while a switched workspace has still
    /// to mount its manuscript.
    awaiting: bool,
    /// The control this host last moved focus to, while it still holds it.
    placed: Option<WidgetId>,
}
impl Focus {
    pub fn synchronize_manuscript(
        &mut self,
        root: &mut RenderRoot,
        editing: Option<&EditingTarget>,
        request: Option<&EditRequest>,
    ) {
        if self.editing.as_ref() != editing {
            if editing.is_none() && super::manuscript::focused(root).is_some() {
                root.focus_on(None);
            }
            self.editing = editing.cloned();
        }
        if self.edit_request.as_ref() == request {
            return;
        }
        let Some(target) = request
            .map(EditRequest::target)
            .filter(|target| Some(*target) == editing)
        else {
            self.edit_request = request.cloned();
            return;
        };
        let Some(field) = super::manuscript::find(root.get_subwindow_root(0), target) else {
            // Retry this explicit request after its field has mounted.
            return;
        };
        self.edit_request = request.cloned();
        super::panes::reveal_editor(root, field);
    }
    /// Move focus into a modal surface as it opens, and back to where it was when it closes.
    fn synchronize_modal(&mut self, root: &mut RenderRoot, context: &Context) {
        if self.modal == context.modal {
            // A modal mounted after its context: focus it once it has its default control.
            if self.modal.is_some() && self.modal_return.is_none() {
                self.enter_modal(root);
            } else if self.modal.is_some() {
                // Its focused control went away, as a renamed heading's field gives way to its
                // slip, or its default moved, as a rename that ends and starts again in another
                // place within one pass: focus the new default, keeping where focus returns. A
                // control marked to hand focus on, as the Configure preview slip's Start while the
                // preview prepares, gives it to the surface's marked successor, Cancel
                // preparation, first; any other, such as a paging button at its last page, to the
                // default.
                let default = default_focus(root);
                let lost = root.focused_widget().is_none();
                let handed_on = lost && self.last.is_some_and(|last| returns_focus(root, last));
                let target = if handed_on {
                    modal_return_focus(root).or(default)
                } else {
                    default
                };
                if target.is_some() && (lost || default != self.modal_default) {
                    root.focus_on(target);
                    self.modal_default = default;
                }
            }
            return;
        }
        match (self.modal, context.modal) {
            (None, Some(_)) => {
                self.modal_return = None;
                self.enter_modal(root);
            }
            (Some(closed), None) => {
                let opener = self.modal_return.take().flatten();
                if opener.is_some_and(|target| root.focus_on(Some(target))) {
                    // Back on the control that opened the surface.
                } else if closed == Modal::PreviewInputs
                    && super::panes::focus_pane(root, Pane::Preview)
                {
                    // The preview's inputs return to the preview they set up when their opener
                    // has gone: a Workspace menu item closes with its menu as the slip opens, so
                    // nothing held focus to return to.
                } else if opener.is_some() {
                    // The control was rebuilt, as a renamed row is: focus its successor.
                    root.focus_on(return_focus(root));
                }
            }
            _ => self.enter_modal(root),
        }
        self.modal = context.modal;
    }
    /// Keep focus on a mounted modal surface: whatever moved it behind the surface this pass, as
    /// a manuscript field restored under a rename's slip, focus goes to the surface's default.
    pub fn hold_modal(&mut self, root: &mut RenderRoot, context: &Context) {
        if context.modal.is_none() {
            return;
        }
        if root
            .focused_widget()
            .is_some_and(|focused| outside_modal(root, focused))
            && let Some(target) = default_focus(root)
        {
            root.focus_on(Some(target));
        }
    }
    /// Hang an inline rename's slip from the heading or row it renames, and the Configure preview
    /// slip under its action, again whenever that moves.
    fn synchronize_slip(&mut self, root: &mut RenderRoot, context: &Context) {
        if context.modal != Some(Modal::Rename) {
            self.rename_slip = None;
        }
        if root.needs_rewrite_passes() {
            return;
        }
        if context.modal == Some(Modal::Rename) {
            self.place_rename_slip(root, context);
        }
        self.place_inputs_slip(root, context);
    }
    fn place_rename_slip(&mut self, root: &RenderRoot, context: &Context) {
        let Some((x, y)) = slip_anchor(root) else {
            return;
        };
        if self.rename_slip != Some((x, y)) {
            self.rename_slip = Some((x, y));
            let _ = context.proxy.message(Invocation {
                action: Action::PlaceRenameSlip { x, y },
                generation: context.generation,
            });
        }
    }
    /// The inputs slip floats over the preview's paper, so it is placed in that layer: where the
    /// head ends and how much room the layer has, measured whenever the preview shows so the slip
    /// opens in place, and its action's offset, which marks itself only while the slip is open.
    fn place_inputs_slip(&mut self, root: &mut RenderRoot, context: &Context) {
        // The host is looked for first, so a screen without a preview is walked once.
        let Some((left, top, height)) = slip_host(root) else {
            self.inputs_slip = None;
            return;
        };
        let Some(head) = slip_head(root) else {
            self.inputs_slip = None;
            return;
        };
        let open = context.modal == Some(Modal::PreviewInputs);
        // Measured only while open; the app keeps the last place it was told.
        let x = open
            .then(|| slip_anchor(root))
            .flatten()
            .map(|corner| corner.0.saturating_sub(left));
        let anchor = InputsAnchor {
            x,
            head: head.saturating_sub(top),
            height,
        };
        if self.inputs_slip != Some(anchor) {
            // A move leaves the scroll that showed the focused value in the old geometry: show
            // it again once the move has settled.
            self.inputs_moved = open;
            self.inputs_slip = Some(anchor);
            let _ = context.proxy.message(Invocation {
                action: Action::PlaceInputsSlip(anchor),
                generation: context.generation,
            });
        } else if std::mem::take(&mut self.inputs_moved) {
            super::panes::reveal_focused_entry(root);
        }
    }
    fn enter_modal(&mut self, root: &mut RenderRoot) {
        let Some(target) = default_focus(root) else {
            return;
        };
        self.modal_return = Some(root.focused_widget().filter(|focused| *focused != target));
        self.modal_default = Some(target);
        root.focus_on(Some(target));
    }
    /// Move focus to the first problem's wedge when the writer asks, once it has mounted.
    fn synchronize_problem(&mut self, root: &mut RenderRoot, context: &Context) {
        let request = context.attention.problem_request();
        if request != self.problem {
            self.problem = request;
            self.problem_pending = true;
        }
        if !self.problem_pending || root.needs_rewrite_passes() {
            return;
        }
        if let Some(wedge) = first_wedge(root) {
            self.problem_pending = false;
            root.focus_on(Some(wedge));
            root.handle_access_event(accesskit::ActionRequest {
                action: accesskit::Action::ScrollIntoView,
                target_tree: accesskit::TreeId::ROOT,
                target_node: wedge.to_raw().into(),
                data: None,
            });
        }
    }
    pub fn synchronize(&mut self, root: &mut RenderRoot, context: &Context) {
        self.synchronize_modal(root, context);
        self.synchronize_slip(root, context);
        self.synchronize_problem(root, context);
        let picker = context.picker_open;
        let generation = context.generation;
        if picker != self.picker {
            if picker {
                self.return_to = root.focused_widget().or(self.last);
                place_picker(root, context, root.focused_widget());
                root.focus_on(find(root, &Kind::Query));
            } else if !root.focus_on(self.return_to) || self.return_to.is_none() {
                let admitted = context
                    .editing
                    .as_ref()
                    .and_then(|target| super::manuscript::find(root.get_subwindow_root(0), target));
                root.focus_on(admitted);
            }
            self.picker = picker;
        } else if picker && self.picker_instance != context.picker_instance {
            root.focus_on(find(root, &Kind::Query));
        }
        self.picker_instance.clone_from(&context.picker_instance);
        if !picker && context.modal.is_none() {
            self.recover(root, context);
        }
        if !picker {
            self.last = root.focused_widget().or(self.last);
            self.revealed = None;
        } else if self.revealed != Some(generation) {
            if let Some(id) = find(root, &Kind::ActiveResult) {
                root.handle_access_event(accesskit::ActionRequest {
                    action: accesskit::Action::ScrollIntoView,
                    target_tree: accesskit::TreeId::ROOT,
                    target_node: id.to_raw().into(),
                    data: None,
                });
            }
            self.revealed = Some(generation);
        }
    }
    /// Focus never falls out of the window: when the control holding it goes away, as a closed
    /// decision's invoker, a finished preview step's Continue or the line under a view switch, it
    /// moves to the marked successor, the line being written, or the marked fallback such as the
    /// chosen view segment. A window that has never held focus starts on its default control, such
    /// as the welcome page's chosen tab.
    fn recover(&mut self, root: &mut RenderRoot, context: &Context) {
        let focused = root.focused_widget();
        if focused != self.placed {
            self.placed = None;
        }
        // A control this host placed focus on that has lost its mark, as the segment of a view
        // the writer then switched away from, gives focus on as if it had gone.
        let stale = focused.is_some_and(|id| self.placed == Some(id) && !marked(root, id));
        if focused.is_none() && !self.held && self.last.is_none() {
            // Nothing has ever held focus here.
            let start = default_focus(root);
            if start.is_some() {
                self.placed = start;
                root.focus_on(start);
            }
        } else if stale || (focused.is_none() && self.held) {
            let target = return_focus(root)
                .or_else(|| {
                    context.editing.as_ref().and_then(|target| {
                        super::manuscript::find(root.get_subwindow_root(0), target)
                    })
                })
                .or_else(|| fallback_focus(root))
                .or_else(|| default_focus(root));
            if target.is_some() {
                self.placed = target;
                root.focus_on(target);
            }
            self.awaiting = target.is_none();
        } else {
            self.awaiting = false;
        }
    }
    /// Note whether focus is held once every part of the host has had its pass. Focus that went
    /// missing with nothing to take it counts as held, so a later pass gives it on.
    pub fn settle(&mut self, root: &RenderRoot) {
        self.held = root.focused_widget().is_some() || self.awaiting;
    }
    pub fn kind(&mut self, root: &RenderRoot, generation: CommandGeneration) -> Kind {
        let Some(focused) = root.focused_widget() else {
            self.field = None;
            return Kind::Other;
        };
        if let Some((cached, scope, kind)) = &self.field
            && *cached == focused
            && *scope == generation
        {
            return kind.clone();
        }
        // Picker selection can change a retained button's role in a new command scope.
        let mut widget = root.get_subwindow_root(0);
        let kind = loop {
            if widget.id() == focused {
                break role(widget);
            }
            if let Some(input) = widget.downcast::<TextInput>() {
                break if input.area_pod().id() == focused {
                    role(widget)
                } else {
                    Kind::Other
                };
            }
            let Some(child) = widget
                .children()
                .into_iter()
                .find(|child| child.ctx().has_focus_target())
            else {
                break Kind::Other;
            };
            widget = child;
        };
        self.field = Some((focused, generation, kind.clone()));
        kind
    }
}
fn role(widget: WidgetRef<'_, dyn Widget>) -> Kind {
    if widget
        .downcast::<Button>()
        .is_some_and(|row| row.get_prop::<picker::ActiveResult>().0)
    {
        return Kind::ActiveResult;
    }
    let Some(input) = widget.downcast::<TextInput>() else {
        return Kind::Other;
    };
    if let Some(target) = &input.get_prop::<TranslationField>().0 {
        Kind::Translation(target.clone())
    } else if input.get_prop::<crate::app::ProjectField>().0 {
        Kind::ProjectForm
    } else if input.get_prop::<picker::QueryField>().0 {
        Kind::Query
    } else if input.get_prop::<crate::view::Manuscript>().0
        || input.get_prop::<view::ArgumentField>().0
    {
        Kind::Manuscript
    } else {
        Kind::Text
    }
}
