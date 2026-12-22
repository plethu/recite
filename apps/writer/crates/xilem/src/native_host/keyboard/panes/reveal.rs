//! Scrolling a control, or the whole entry it belongs to, into view within its pane.
use super::*;
pub(in crate::native_host::keyboard) fn reveal(root: &mut RenderRoot, id: WidgetId) -> bool {
    reveal_entry(
        root,
        Entry {
            focus: id,
            context: id,
        },
    )
}
pub(super) fn reveal_entry(root: &mut RenderRoot, entry: Entry) -> bool {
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
        select_proposal(root, entry.focus);
        return true;
    }
    false
}
fn select_proposal(root: &mut RenderRoot, focused: WidgetId) {
    let control = focused_control(root, focused);
    let proposed = root
        .get_widget(control)
        .and_then(|widget| widget.downcast::<TextInput>())
        .is_some_and(|input| input.get_prop::<EntrySelects>().0);
    if proposed {
        root.edit_widget(focused, |mut widget| {
            let mut area = widget.downcast::<TextArea<true>>();
            let end = area.widget.text().to_string().len();
            TextArea::select_byte_range(&mut area, 0, end);
        });
    }
}
/// Explicit passage navigation gives the editor context without changing ordinary tabbing.
pub(in crate::native_host::keyboard) fn reveal_editor(root: &mut RenderRoot, id: WidgetId) {
    if !reveal(root, id) {
        return;
    }
    let Some(focused) = root.focused_widget() else {
        return;
    };
    let control = focused_control(root, focused);
    let mut widget = root.get_subwindow_root(0);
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
pub(in crate::native_host::keyboard) fn reveal_focused_entry(root: &mut RenderRoot) {
    let Some(focused) = root.focused_widget() else {
        return;
    };
    if let Some(context) = entry_context(root.get_subwindow_root(0), focused, None) {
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
pub(in crate::native_host::keyboard) fn reveal_focused(root: &mut RenderRoot) {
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
    let mut widget = root.get_subwindow_root(0);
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
