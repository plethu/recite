//! Writer's whole page mounted with its real workers, and what tests do to it as a writer would.
use super::access_node;
use super::mounted::{Drive, Logic, Query, ViewHarness, field, mount_with, window};
use crate::attention::PassageField;
use crate::{Phase, Writer};
use recite_writer_app::external_editor::Request as EditorRequest;
use recite_writer_app::navigation::worker::Job as NavigationJob;
use recite_writer_app::prose::Request as ProseRequest;
use recite_writer_app::workspaces::tools::Job as ToolJob;
use recite_writer_session::project::save::sequence;
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;
use xilem::WidgetView;
use xilem::masonry::accesskit::Action;
use xilem::masonry::testing::TestHarnessParams;
use xilem::masonry::widgets::{Passthrough, TextArea};

/// The longest a test waits for one of Writer's workers to reply.
const WORKERS: Duration = Duration::from_secs(10);

/// Writer's page as its window mounts it.
pub(crate) fn page(writer: &mut Writer) -> impl WidgetView<Writer, Widget = Passthrough> + use<> {
    crate::keyed::keyed((), crate::view::writer(writer))
}

/// `writer`'s page mounted with its real workers, once they have started, and with focus on the
/// manuscript as the native host gives it. Channels the test installed, to hold a worker's jobs in
/// its own hands, replace that worker's own.
pub(crate) fn mount_writer(writer: Writer) -> ViewHarness<Writer, impl Logic<Writer>> {
    mount_writer_with(writer, window())
}

/// As [`mount_writer`], in a window `params` sizes and scales.
pub(crate) fn mount_writer_with(
    mut writer: Writer,
    params: TestHarnessParams,
) -> ViewHarness<Writer, impl Logic<Writer>> {
    let installed = Channels::take(&mut writer);
    let mut mounted = mount_with(writer, page, params);
    start_workers(&mut mounted, |writer| writer);
    installed.restore(mounted.state_mut());
    if let Some(manuscript) = mounted.try_get(field("Manuscript")) {
        mounted.harness_mut().focus_on(manuscript);
    }
    mounted
}

/// Settles `mounted` until the workers of the Writer `writer` finds in its state have started,
/// as they have once a window has run for a moment.
pub(crate) fn start_workers<S: 'static, L: Logic<S>>(
    mounted: &mut ViewHarness<S, L>,
    writer: impl Fn(&S) -> &Writer,
) {
    loop {
        let state = writer(mounted.state());
        if state.work.sender.is_some()
            && state.navigation.sender.is_some()
            && state.navigation.runtime.is_some()
        {
            return;
        }
        assert!(mounted.wait_for_message(WORKERS), "Writer's workers start");
        mounted.settle();
    }
}

/// The channels to Writer's workers that a test can hold.
struct Channels {
    work: Option<UnboundedSender<sequence::Work>>,
    navigation: Option<UnboundedSender<NavigationJob>>,
    runtime: Option<Handle>,
    external: Option<UnboundedSender<Arc<EditorRequest>>>,
    prose: Option<UnboundedSender<ProseRequest>>,
    tools: Option<UnboundedSender<ToolJob>>,
}
impl Channels {
    fn take(writer: &mut Writer) -> Self {
        Self {
            work: writer.work.sender.take(),
            navigation: writer.navigation.sender.take(),
            runtime: writer.navigation.runtime.take(),
            external: writer.external.sender.take(),
            prose: writer.prose.sender.take(),
            tools: writer.workspaces.tools.sender.take(),
        }
    }
    /// Put back each channel the test held, leaving the workers' own where it held none.
    fn restore(self, writer: &mut Writer) {
        fn keep<T>(installed: Option<T>, own: &mut Option<T>) {
            if installed.is_some() {
                *own = installed;
            }
        }
        keep(self.work, &mut writer.work.sender);
        keep(self.navigation, &mut writer.navigation.sender);
        keep(self.runtime, &mut writer.navigation.runtime);
        keep(self.external, &mut writer.external.sender);
        keep(self.prose, &mut writer.prose.sender);
        keep(self.tools, &mut writer.workspaces.tools.sender);
    }
}

/// What Writer's tests do to its mounted page, each finished before it returns.
pub(crate) trait Writing {
    /// Use each control named in `names` in turn as a writer would: press a button, or put the
    /// caret in a passage's field, then wait for the save and navigation it starts.
    fn click(&mut self, names: &[&str]);
    /// As [`click`](Self::click), for controls inside the group named `scope`, such as a menu
    /// that repeats a toolbar's actions.
    fn click_in(&mut self, scope: &str, names: &[&str]);
    /// Wait until the save and navigation workers have nothing left to do.
    fn finish(&mut self);
    /// The names and values the page shows, as assistive technology reads them.
    fn texts(&mut self) -> Vec<String>;
}
impl<L: Logic<Writer>> Writing for ViewHarness<Writer, L> {
    #[track_caller]
    fn click(&mut self, names: &[&str]) {
        use_controls(self, None, names);
    }
    #[track_caller]
    fn click_in(&mut self, scope: &str, names: &[&str]) {
        use_controls(self, Some(scope), names);
    }
    #[track_caller]
    fn finish(&mut self) {
        loop {
            self.settle();
            let state = self.state();
            if !state.work.busy() && !state.navigation.busy() {
                return;
            }
            assert!(self.wait_for_message(WORKERS), "Writer's workers finish");
        }
    }
    fn texts(&mut self) -> Vec<String> {
        self.settle();
        let shown = self.all(Query::new());
        let harness = self.harness();
        shown
            .into_iter()
            .filter_map(|tag| access_node(harness, harness.get_widget(tag).id()))
            // A field's contents are its text runs, as assistive technology reads them.
            .flat_map(|node| {
                let contents = node
                    .supports_text_ranges()
                    .then(|| node.document_range().text());
                [node.label(), node.value().or(contents)]
            })
            .flatten()
            .collect()
    }
}

#[track_caller]
fn use_controls<L: Logic<Writer>>(
    mounted: &mut ViewHarness<Writer, L>,
    scope: Option<&str>,
    names: &[&str],
) {
    mounted.settle();
    for name in names {
        let scope = scope.map(|scope| mounted.get(scope));
        // A control, not a pane or caption of the same name.
        let mut control = Query::new()
            .name(*name)
            .matching(|node| node.data().supports_action(Action::Click) || node.is_text_input());
        if let Some(scope) = scope {
            control = control.within(scope);
        }
        let id = mounted.id(control);
        let tag = mounted.harness_mut().make_dyn_tag_for_widget(id);
        if mounted
            .harness()
            .get_widget_with_id(id)
            .downcast::<TextArea<true>>()
            .is_some()
        {
            // The native host tells the shell which passage the caret is in.
            mounted.harness_mut().focus_on(tag);
            let target = PassageField::focused(mounted.root_widget(), id);
            mounted.state_mut().native_field_focus(target);
        } else {
            mounted.harness_mut().accessibility_click_on(tag);
        }
        mounted.finish();
        if *name == "Close"
            && matches!(
                mounted.state().phase(),
                Phase::ConfirmClose | Phase::ConfirmExit
            )
        {
            // The close decision is reached from the keyboard, its safe choice first.
            let mut focused = None;
            for _ in 0..3 {
                mounted.harness_mut().press_tab_key(false);
                let harness = mounted.harness();
                focused = harness
                    .focused_widget_id()
                    .and_then(|id| access_node(harness, id)?.label());
                if focused.as_deref() == Some("Keep editing") {
                    break;
                }
            }
            assert_eq!(focused.as_deref(), Some("Keep editing"));
        }
    }
}
