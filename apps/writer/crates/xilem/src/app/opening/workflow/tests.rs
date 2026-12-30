use super::*;
use crate::tests::support::worker::Replies as _;
use std::sync::Mutex;
use std::time::Duration;
use xilem::{
    core::{MessageCtx, MessageResult, Mut, ViewMarker, views::fork},
    testing::ViewHarness,
    views::label,
};

/// What the window showed of an opening: whether a chooser is up, a load is underway and an
/// editor is installed.
type Shown = (bool, bool, bool);

#[test]
fn creating_and_opening_a_project_use_terminal_worker_receipts_and_preserve_existing_files() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Created project");
    let mut app = App::empty();
    app.preferences.config.writer.presentation =
        app.preferences.config.writer.presentation.with_split(true);
    let shown = Arc::new(Mutex::new(Vec::<Shown>::new()));
    let mut mounted = ViewHarness::new(app, {
        let shown = shown.clone();
        move |app: &mut App| {
            shown.lock().unwrap().push((
                app.auxiliary,
                app.opening.is_some(),
                app.writer.is_some(),
            ));
            fork(label("Worker"), worker())
        }
    });
    let app = mounted.state_mut();
    app.creating = true;
    app.path = path.display().to_string();
    app.name = "Native workflow".into();
    app.open_selected();
    assert!(app.auxiliary);
    while mounted.state().auxiliary || mounted.state().opening.is_some() {
        mounted.reply();
    }
    // The view rebuilds after each receipt, so the created project's load is shown before it
    // finishes, whenever the load's own receipt arrived.
    assert!(
        shown.lock().unwrap().contains(&(false, true, false)),
        "creation alone must not install an unprepared editor: {:?}",
        shown.lock().unwrap()
    );
    let app = mounted.state();
    assert!(!app.show_welcome());
    let writer = app.writer.as_ref().unwrap();
    assert_eq!(writer.map.workspace, crate::map::Workspace::Split);
    assert_eq!(writer.session.project().unwrap().root(), path);
    assert!(
        writer
            .session
            .model()
            .document()
            .source()
            .contains(":: start default")
    );
    let original = std::fs::read_to_string(path.join("recite.project.toml")).unwrap();
    let source = writer.session.model().document().source_snapshot();
    let app = mounted.state_mut();
    app.name = "Do not replace".into();
    app.open_selected();
    mounted.reply();
    let app = mounted.state();
    assert!(!app.auxiliary && app.opening.is_none());
    assert_ne!(app.status, "");
    assert_eq!(
        std::fs::read_to_string(path.join("recite.project.toml")).unwrap(),
        original
    );
    assert_eq!(
        app.writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .document()
            .source(),
        source.as_ref()
    );
}

/// The first prepared project's retirement, which the test holds as a slow retirement would.
enum Hold {
    Waiting,
    Held {
        release: mpsc::SyncSender<Option<Box<Writer>>>,
        retired: mpsc::Receiver<Option<Box<Writer>>>,
    },
    Released,
}

/// The project worker, with its first prepared project accepted through a retirement the test
/// holds instead of the worker's own.
struct Holding<V> {
    worker: V,
    hold: Arc<Mutex<Hold>>,
}
impl<V> ViewMarker for Holding<V> {}
impl<V: View<App, (), ViewCtx, Element = NoElement>> View<App, (), ViewCtx> for Holding<V> {
    type Element = NoElement;
    type ViewState = V::ViewState;
    fn build(&self, ctx: &mut ViewCtx, app: &mut App) -> (NoElement, V::ViewState) {
        self.worker.build(ctx, app)
    }
    fn rebuild(
        &self,
        prev: &Self,
        state: &mut V::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, NoElement>,
        app: &mut App,
    ) {
        self.worker.rebuild(&prev.worker, state, ctx, element, app);
    }
    fn teardown(&self, state: &mut V::ViewState, ctx: &mut ViewCtx, element: Mut<'_, NoElement>) {
        self.worker.teardown(state, ctx, element);
    }
    fn message(
        &self,
        state: &mut V::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, NoElement>,
        app: &mut App,
    ) -> MessageResult<()> {
        let mut hold = self.hold.lock().unwrap();
        let held = message.remaining_path().is_empty() && matches!(*hold, Hold::Waiting);
        let opened = held
            .then(|| message.maybe_take_message(|output| matches!(output, Output::Opened(_))))
            .flatten();
        let Some(mut output) = opened else {
            drop(hold);
            return self.worker.message(state, message, element, app);
        };
        let Output::Opened(opened) = output.as_mut() else {
            unreachable!("only a prepared project is taken");
        };
        let (retire, retired) = mpsc::sync_channel(1);
        let release = std::mem::replace(&mut opened.retire, retire);
        *hold = Hold::Held { release, retired };
        app.accept_project_output(*output);
        MessageResult::Action(())
    }
}

#[test]
fn an_observed_cancelled_load_retires_its_project_before_the_worker_is_reused() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let hold = Arc::new(Mutex::new(Hold::Waiting));
    let mut mounted = ViewHarness::new(App::empty(), {
        let hold = hold.clone();
        move |_: &mut App| {
            fork(
                label("Worker"),
                Holding {
                    worker: worker(),
                    hold: hold.clone(),
                },
            )
        }
    });
    mounted.state_mut().path = directory.path().display().to_string();
    mounted.state_mut().open_selected();
    // Cancelled once the project is prepared, before the window has taken it.
    assert!(mounted.wait_for_message(Duration::from_secs(5)));
    mounted.state_mut().cancel_open();
    mounted.settle();
    let app = mounted.state();
    assert!(app.writer.is_none() && app.opening.is_none());
    assert!(app.status.contains("cancelled"));
    let Hold::Held { release, retired } =
        std::mem::replace(&mut *hold.lock().unwrap(), Hold::Released)
    else {
        panic!("the prepared project was held");
    };
    // Hold the rejected owner after the UI has acknowledged cancellation.
    // A new load must not race its recovery lease, even while retirement is delayed.
    let rejected = retired
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .expect("cancelled load returns its project owner");
    mounted.state_mut().open_selected();
    assert!(!mounted.wait_for_message(Duration::from_millis(120)));
    release.send(Some(rejected)).unwrap();
    mounted.reply();
    assert_eq!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .document()
            .source(),
        recite_writer_model::FIXTURE
    );
}

#[test]
fn unavailable_project_worker_keeps_the_open_document_and_reports_each_requested_action() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let mut app = App::with_writer(open(&directory).unwrap());
    let before = app.writer.as_ref().unwrap().session.model().recovery();
    app.browse();
    assert!(!app.auxiliary && app.status.contains("unavailable"));
    app.path = directory.path().display().to_string();
    app.open_selected();
    assert!(app.opening.is_none() && app.status.contains("unavailable"));
    app.creating = true;
    app.name = "Preserved".into();
    app.open_selected();
    assert!(!app.auxiliary && app.status.contains("unavailable"));
    app.show_examples();
    assert!(app.opening.is_none());
    assert_eq!(
        app.writer.as_ref().unwrap().session.model().recovery(),
        before
    );
}
