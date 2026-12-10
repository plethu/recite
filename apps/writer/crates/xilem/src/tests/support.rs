use super::*;
use crate::navigation::worker::Job as NavigationJob;
use masonry::testing::TestHarness;
pub(crate) use recite_writer_app::test_support::{
    finish_navigation, finish_work, open, project, save,
};
use recite_writer_session::project::save::sequence;
use std::sync::Arc;
use tokio::sync::mpsc as async_mpsc;
use xilem::core::{
    DynMessage, MessageCtx, ProxyError, RawProxy, SendMessage, View as _, ViewId, ViewPathTracker,
};
use xilem::{ViewCtx, WidgetView};
pub(crate) mod mounted;
pub(crate) mod worker;

#[derive(Debug)]
pub(crate) struct NoProxy;
impl RawProxy for NoProxy {
    fn send_message(&self, _path: Arc<[ViewId]>, message: SendMessage) -> Result<(), ProxyError> {
        Err(ProxyError::DriverFinished(message))
    }
    fn dyn_debug(&self) -> &dyn std::fmt::Debug {
        self
    }
}

/// The Writer's view built once into a harness, for reading its accessibility tree.
fn built(
    writer: &mut Writer,
) -> Result<TestHarness<masonry::widgets::SizedBox>, Box<dyn std::error::Error>> {
    let runtime = Arc::new(tokio::runtime::Runtime::new()?);
    let mut context = ViewCtx::new(Arc::new(NoProxy), runtime);
    let view = view::writer(writer);
    let (pod, _) = view.build(&mut context, writer);
    let root = masonry::core::NewWidget::new(masonry::widgets::SizedBox::new(pod.new_widget));
    Ok(TestHarness::create_with_size(
        masonry::theme::default_property_set(),
        root,
        (900, 650),
    ))
}

/// Whether the disclosure named `name` reports `expanded`.
pub(crate) fn is_expanded(writer: &mut Writer, name: &str) -> bool {
    let Ok(harness) = built(writer) else {
        return false;
    };
    let tree = harness.access_tree();
    let mut pending = vec![tree.state().root()];
    while let Some(node) = pending.pop() {
        if node.label().as_deref() == Some(name) && node.data().is_expanded() == Some(true) {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

/// Whether the toggle named `name` reports itself pressed (`true`) or released (`false`).
pub(crate) fn is_pressed(writer: &mut Writer, name: &str, pressed: bool) -> bool {
    let Ok(harness) = built(writer) else {
        return false;
    };
    let want = if pressed {
        masonry::accesskit::Toggled::True
    } else {
        masonry::accesskit::Toggled::False
    };
    let tree = harness.access_tree();
    let mut pending = vec![tree.state().root()];
    while let Some(node) = pending.pop() {
        if node.label().as_deref() == Some(name) && node.toggled() == Some(want) {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

pub(crate) fn labels(writer: &mut Writer) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let harness = built(writer)?;
    let tree = harness.access_tree();
    let mut pending = vec![tree.state().root()];
    let mut labels = vec![];
    while let Some(node) = pending.pop() {
        if let Some(label) = node.label() {
            labels.push(label);
        }
        if let Some(value) = node.value() {
            labels.push(value);
        }
        pending.extend(node.children());
    }
    Ok(labels)
}

// Drive actual view callbacks through the same message path as Xilem's window driver.
pub(crate) fn click(writer: &mut Writer, names: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let mut context = ViewCtx::new(Arc::new(NoProxy), Arc::new(tokio::runtime::Runtime::new()?));
    let mut view = view::writer(writer);
    let (pod, mut state) = view.build(&mut context, writer);
    let (sender, mut requests) = async_mpsc::unbounded_channel();
    writer.work.sender = Some(sender);
    let (navigation_sender, mut navigation_requests) = async_mpsc::unbounded_channel();
    writer.navigation.sender = Some(navigation_sender);
    writer.navigation.runtime = Some(context.runtime().handle().clone());
    let mut harness = TestHarness::create_with_size(
        masonry::theme::default_property_set(),
        pod.new_widget,
        (900, 650),
    );
    flush_native(
        writer,
        &mut harness,
        &mut context,
        &mut view,
        &mut state,
        &mut requests,
        &mut navigation_requests,
        view::writer,
    )?;
    let mut pending = vec![harness.root_widget().as_dyn()];
    let mut field = None;
    while let Some(widget) = pending.pop() {
        if context.get_id_path(widget.id()).is_some()
            && native_label(&harness, widget.id()).as_deref() == Some("Manuscript")
        {
            field = Some(widget.id());
            break;
        }
        pending.extend(widget.children());
    }
    if writer.phase() == Phase::Writing
        && let Some(field) = field
    {
        let target = harness.make_dyn_tag_for_widget(field);
        harness.focus_on(target);
    }
    for name in names {
        let mut pending = vec![harness.root_widget().as_dyn()];
        let id = loop {
            let widget = pending
                .pop()
                .ok_or_else(|| format!("missing action {name}"))?;
            if context.get_id_path(widget.id()).is_some()
                && native_label(&harness, widget.id()).as_deref() == Some(name)
            {
                break widget.id();
            }
            pending.extend(widget.children());
        };
        let field = harness
            .get_widget_with_id(id)
            .downcast::<masonry::widgets::TextArea<true>>()
            .is_some();
        harness.process_access_event(masonry::accesskit::ActionRequest {
            action: if field {
                masonry::accesskit::Action::Focus
            } else {
                masonry::accesskit::Action::Click
            },
            target_tree: masonry::accesskit::TreeId::ROOT,
            target_node: id.to_raw().into(),
            data: None,
        });
        if field {
            let target = harness.focused_widget_id().and_then(|id| {
                crate::attention::PassageField::focused(harness.root_widget().as_dyn(), id)
            });
            writer.native_field_focus(target);
        }
        flush_native(
            writer,
            &mut harness,
            &mut context,
            &mut view,
            &mut state,
            &mut requests,
            &mut navigation_requests,
            view::writer,
        )?;
        if *name == "Close" && matches!(writer.phase(), Phase::ConfirmClose | Phase::ConfirmExit) {
            let mut focused = None;
            for _ in 0..3 {
                harness.press_tab_key(false);
                focused = harness
                    .focused_widget_id()
                    .and_then(|id| native_label(&harness, id));
                if focused.as_deref() == Some("Keep editing") {
                    break;
                }
            }
            assert_eq!(focused.as_deref(), Some("Keep editing"));
        }
    }
    Ok(())
}

/// The accessibility node of the widget `id`.
///
/// Tests find controls by their accessible names, so they hold widget ids rather than the tags
/// the harness's own lookups take; a widget's node has the widget's id.
pub(crate) fn access_node<W: masonry::core::Widget>(
    harness: &TestHarness<W>,
    id: masonry::core::WidgetId,
) -> Option<accesskit_consumer::NodeRef<'_>> {
    harness.access_tree().state().node_by_tree_local_id(
        masonry::accesskit::NodeId(id.to_raw()),
        masonry::accesskit::TreeId::ROOT,
    )
}

pub(crate) fn native_label<W: masonry::core::Widget>(
    harness: &TestHarness<W>,
    id: masonry::core::WidgetId,
) -> Option<String> {
    access_node(harness, id)?.label()
}
#[expect(
    clippy::too_many_arguments,
    reason = "the pump threads each part of the mounted view through, as the native host does"
)]
pub(crate) fn flush_native<V: WidgetView<Writer, Widget: Sized>>(
    writer: &mut Writer,
    harness: &mut TestHarness<V::Widget>,
    context: &mut ViewCtx,
    view: &mut V,
    state: &mut V::ViewState,
    work: &mut async_mpsc::UnboundedReceiver<sequence::Work>,
    navigation: &mut async_mpsc::UnboundedReceiver<NavigationJob>,
    make: fn(&Writer) -> V,
) -> Result<(), Box<dyn std::error::Error>> {
    for _ in 0..20 {
        let mut changed = false;
        while let Some((action, source)) = harness.pop_action_erased() {
            let path = context
                .get_id_path(source)
                .ok_or("missing view path")?
                .clone();
            let mut message = MessageCtx::new(
                std::mem::take(context.environment()),
                path,
                DynMessage(action),
            );
            harness.edit_root_widget(|root| {
                view.message(state, &mut message, root, writer);
            });
            *context.environment() = message.finish().0;
            changed = true;
        }
        finish_work(writer, work)?;
        finish_navigation(writer, navigation)?;
        let next = make(writer);
        harness.edit_root_widget(|root| next.rebuild(view, state, context, root, writer));
        *view = next;
        harness.redraw();
        if !changed {
            return Ok(());
        }
    }
    Err("native actions did not settle".into())
}
