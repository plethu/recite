//! Native pane geometry and focus history stay outside product commands.
use super::*;
use crate::attention::{EntryContext, EntrySkip, Pane, PaneEntry, PaneMotion, PaneRequest, Region};
use crate::presentation::group::Group;
use crate::workspaces::Screen;
use xilem::masonry::{
    accesskit,
    core::{Widget, WidgetRef},
    kurbo::Point,
    widgets::{Button, Flex, Portal, SizedBox, TextArea},
};

#[derive(Default)]
enum WritingFocus {
    #[default]
    Workspace,
    Focused {
        return_to: Option<WidgetId>,
    },
}
#[derive(Default)]
pub(super) struct Attention {
    writing: WritingFocus,
    request: Option<PaneRequest>,
    last: Option<WidgetId>,
    screen: Option<Screen>,
    writing_target: Option<WidgetId>,
}
struct Target {
    pane: Pane,
    center: Point,
    focused: bool,
    entry: Entry,
}
#[derive(Clone, Copy)]
struct Entry {
    focus: WidgetId,
    context: WidgetId,
}
impl Attention {
    pub fn synchronize(&mut self, root: &mut RenderRoot, context: &Context) {
        if context.picker_open {
            return;
        }
        let Some(screen) = context.screen else {
            return;
        };
        if self.screen != Some(screen) {
            if screen == Screen::Write {
                if self
                    .writing_target
                    .is_none_or(|target| !reveal(root, target))
                {
                    focus_script(root);
                }
            } else {
                focus_pane(root, workspace_pane(screen));
            }
            self.screen = Some(screen);
        } else if screen != Screen::Write && root.focused_widget().is_none() {
            // A control that held focus was disabled or left the sheet, as a run's banner does once
            // the list is current again; focus returns to the sheet rather than the window's top.
            focus_pane(root, workspace_pane(screen));
        }
        if screen != Screen::Write {
            self.synchronize_request(root, context);
            return;
        }
        if matches!(self.writing, WritingFocus::Workspace) && !context.attention.is_focused() {
            self.last = root.focused_widget().or(self.last);
        }
        match (&self.writing, context.attention.is_focused()) {
            (WritingFocus::Workspace, true) => {
                // The command that enters focus may already have moved focus to the script, so
                // return to where focus last was in the workspace.
                self.writing = WritingFocus::Focused {
                    return_to: self.last.or(root.focused_widget()),
                };
                focus_script(root);
            }
            (WritingFocus::Focused { return_to }, false) => {
                if return_to.is_none_or(|id| !reveal(root, id)) {
                    focus_script(root);
                }
                self.writing = WritingFocus::Workspace;
            }
            _ => {}
        }
        self.synchronize_request(root, context);
        self.writing_target = root.focused_widget().or(self.writing_target);
    }
    fn synchronize_request(&mut self, root: &mut RenderRoot, context: &Context) {
        if self.request.as_ref() != context.attention.pane_request() {
            self.request = context.attention.pane_request().cloned();
            if let Some(request) = &self.request {
                move_focus(root, request.motion());
            }
        }
    }
}
fn workspace_pane(screen: Screen) -> Pane {
    match screen {
        Screen::Declarations => Pane::Declarations,
        Screen::Coverage => Pane::Coverage,
        Screen::Build => Pane::Build,
        Screen::Settings => Pane::Settings,
        Screen::Rename => Pane::Rename,
        Screen::External => Pane::External,
        Screen::Localisation => Pane::Localisation,
        Screen::Write => Pane::Script,
    }
}
pub(super) fn focus_script(root: &mut RenderRoot) {
    let panes = targets(root);
    if let Some(target) = panes.iter().find(|target| target.pane == Pane::Script) {
        reveal_entry(root, target.entry);
    }
}
pub(super) fn focus_pane(root: &mut RenderRoot, pane: Pane) -> bool {
    targets(root)
        .iter()
        .find(|target| target.pane == pane)
        .is_some_and(|target| reveal_entry(root, target.entry))
}
fn move_focus(root: &mut RenderRoot, direction: PaneMotion) {
    let panes = targets(root);
    if let PaneMotion::To(pane) = direction {
        if let Some(target) = panes.iter().find(|target| target.pane == pane) {
            reveal_entry(root, target.entry);
        }
        return;
    }
    let Some(origin) = panes
        .iter()
        .find(|target| target.focused)
        .or_else(|| panes.iter().find(|target| target.pane == Pane::Script))
    else {
        return;
    };
    let (dx, dy) = match direction {
        PaneMotion::To(_) => return,
        PaneMotion::Left => (-1., 0.),
        PaneMotion::Right => (1., 0.),
        PaneMotion::Up => (0., -1.),
        PaneMotion::Down => (0., 1.),
        PaneMotion::Next | PaneMotion::Previous => {
            let index = panes
                .iter()
                .position(|target| target.pane == origin.pane)
                .unwrap_or(0);
            let step = if direction == PaneMotion::Next {
                1
            } else {
                panes.len() - 1
            };
            reveal_entry(root, panes[(index + step) % panes.len()].entry);
            return;
        }
    };
    let target = panes
        .iter()
        .filter(|target| target.pane != origin.pane)
        .filter_map(|target| {
            let offset = target.center - origin.center;
            let forward = offset.x * dx + offset.y * dy;
            let sideways = (offset.x * dy - offset.y * dx).abs();
            (forward > 1. && forward > sideways).then_some((target.entry, offset.hypot()))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1));
    if let Some((entry, _)) = target {
        reveal_entry(root, entry);
    }
}
pub(super) fn reveal(root: &mut RenderRoot, id: WidgetId) -> bool {
    reveal_entry(
        root,
        Entry {
            focus: id,
            context: id,
        },
    )
}
fn reveal_entry(root: &mut RenderRoot, entry: Entry) -> bool {
    if root.focus_on(Some(entry.focus)) {
        if entry.context != entry.focus {
            root.handle_access_event(accesskit::ActionRequest {
                action: accesskit::Action::ScrollIntoView,
                target_tree: accesskit::TreeId::ROOT,
                target_node: entry.context.to_raw().into(),
                data: None,
            });
        }
        reveal_focused(root);
        return true;
    }
    false
}
/// Explicit passage navigation gives the editor context without changing ordinary tabbing.
pub(super) fn reveal_editor(root: &mut RenderRoot, id: WidgetId) {
    if !reveal(root, id) {
        return;
    }
    let Some(focused) = root.focused_widget() else {
        return;
    };
    let control = focused_control(root, focused);
    let mut widget = root.get_layer_root(0);
    let mut viewport = None;
    while widget.id() != control {
        if widget.downcast::<Portal<Flex>>().is_some() {
            viewport = Some(widget.id());
        }
        let Some(child) = widget
            .children()
            .into_iter()
            .find(|child| child.ctx().has_focus_target())
        else {
            return;
        };
        widget = child;
    }
    let bounds = widget
        .ctx()
        .window_transform()
        .transform_rect_bbox(widget.ctx().border_box());
    let Some(viewport) = viewport else {
        return;
    };
    let Some(portal) = root
        .get_widget(viewport)
        .and_then(|widget| widget.downcast::<Portal<Flex>>())
    else {
        return;
    };
    let height = portal.ctx().content_box().height();
    let oversized = bounds.height() >= height;
    let anchor = if oversized {
        bounds.origin()
    } else {
        bounds.center()
    };
    let local = portal.ctx().to_local(anchor);
    let position = portal.get_viewport_pos();
    let top = local.y - if oversized { 0. } else { height / 2. };
    let position = Point::new(position.x, position.y + top);
    root.edit_widget(viewport, |mut widget| {
        Portal::set_viewport_pos(&mut widget.downcast::<Portal<Flex>>(), position);
    });
}
/// Bring the focused control's whole entry group into view, as entering its pane does: a value's
/// label, field and hint together, rather than the field alone.
pub(super) fn reveal_focused_entry(root: &mut RenderRoot) {
    let Some(focused) = root.focused_widget() else {
        return;
    };
    if let Some(context) = entry_context(root.get_layer_root(0), focused, None) {
        root.handle_access_event(accesskit::ActionRequest {
            action: accesskit::Action::ScrollIntoView,
            target_tree: accesskit::TreeId::ROOT,
            target_node: context.to_raw().into(),
            data: None,
        });
    }
    reveal_focused(root);
}
/// The nearest `EntryContext` group around `target`, searching down from `widget`.
fn entry_context(
    widget: WidgetRef<'_, dyn Widget>,
    target: WidgetId,
    context: Option<WidgetId>,
) -> Option<WidgetId> {
    let context = if widget
        .downcast::<Flex>()
        .is_some_and(|flex| flex.get_prop::<EntryContext>().0)
    {
        Some(widget.id())
    } else {
        context
    };
    if widget.id() == target {
        return context;
    }
    widget
        .children()
        .into_iter()
        .find_map(|child| entry_context(child, target, context))
}
pub(super) fn reveal_focused(root: &mut RenderRoot) {
    if let Some(id) = root.focused_widget() {
        let control = focused_control(root, id);
        root.handle_access_event(accesskit::ActionRequest {
            action: accesskit::Action::ScrollIntoView,
            target_tree: accesskit::TreeId::ROOT,
            target_node: control.to_raw().into(),
            data: None,
        });
    }
}
fn focused_control(root: &RenderRoot, focused: WidgetId) -> WidgetId {
    let mut widget = root.get_layer_root(0);
    loop {
        if let Some(input) = widget.downcast::<TextInput>() {
            return if input.area_pod().id() == focused {
                input.id()
            } else {
                focused
            };
        }
        let Some(child) = widget
            .children()
            .into_iter()
            .find(|child| child.ctx().has_focus_target())
        else {
            return focused;
        };
        widget = child;
    }
}
fn targets(root: &RenderRoot) -> Vec<Target> {
    let mut targets = Vec::new();
    let mut pending = vec![root.get_layer_root(0)];
    while let Some(widget) = pending.pop() {
        if widget.ctx().is_stashed() || widget.ctx().is_disabled() {
            continue;
        }
        if let Some(pane) = region(widget) {
            if let Some(entry) = pane_entry(widget, pane) {
                targets.push(Target {
                    pane,
                    center: widget.ctx().window_transform() * widget.ctx().border_box().center(),
                    focused: widget.ctx().has_focus_target(),
                    entry,
                });
            }
        } else {
            pending.extend(widget.children());
        }
    }
    targets.sort_by_key(|target| target.pane);
    targets
}
fn region(widget: WidgetRef<'_, dyn Widget>) -> Option<Pane> {
    if let Some(widget) = widget.downcast::<SizedBox>() {
        widget.get_prop::<Region>().0
    } else {
        widget
            .downcast::<Flex>()
            .and_then(|widget| widget.get_prop::<Region>().0)
    }
}
fn pane_entry(widget: WidgetRef<'_, dyn Widget>, pane: Pane) -> Option<Entry> {
    let mut pending = vec![widget];
    while let Some(child) = pending.pop() {
        if child.ctx().is_stashed() || child.ctx().is_disabled() {
            continue;
        }
        if child
            .downcast::<Flex>()
            .is_some_and(|flex| flex.get_prop::<PaneEntry>().0)
            && let Some(target) = first_focusable(child, false)
        {
            let context = child
                .downcast::<Flex>()
                .filter(|flex| flex.get_prop::<EntryContext>().0)
                .map_or(target, |flex| flex.id());
            return Some(Entry {
                focus: target,
                context,
            });
        }
        pending.extend(child.children());
    }
    first_focusable(widget, pane != Pane::Preview)
        .or_else(|| page_heading(widget))
        .map(|focus| Entry {
            focus,
            context: focus,
        })
}
/// A page's heading, which takes focus by code when the page has no control of its own to enter
/// at, as a tool page that can do nothing yet.
fn page_heading(widget: WidgetRef<'_, dyn Widget>) -> Option<WidgetId> {
    let mut pending = vec![widget];
    while let Some(widget) = pending.pop() {
        if widget.ctx().is_stashed() {
            continue;
        }
        if widget
            .downcast::<Group>()
            .is_some_and(|group| group.inner().level() == Some(1))
        {
            return Some(widget.id());
        }
        pending.extend(widget.children().into_iter().rev());
    }
    None
}
fn first_focusable(widget: WidgetRef<'_, dyn Widget>, prefer_text: bool) -> Option<WidgetId> {
    let mut pending = vec![widget];
    let mut fallback = None;
    while let Some(widget) = pending.pop() {
        if widget.ctx().is_stashed() || widget.ctx().is_disabled() {
            continue;
        }
        if widget
            .downcast::<Button>()
            .is_some_and(|button| button.get_prop::<EntrySkip>().0)
        {
            continue;
        }
        if widget.ctx().accepts_focus() {
            // Prefer a writing field over the pane's surrounding action buttons.
            if prefer_text && widget.downcast::<TextArea<true>>().is_some() {
                return Some(widget.id());
            }
            fallback.get_or_insert(widget.id());
        }
        pending.extend(widget.children().into_iter().rev());
    }
    fallback
}
