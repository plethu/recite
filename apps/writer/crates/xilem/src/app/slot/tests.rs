use super::*;
use crate::tests::support::{self, open, project};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::unbounded_channel;
use xilem::{
    core::{MessageProxy, views::fork},
    masonry::{accesskit::Role, testing::TestHarnessParams},
    testing::{Query, ViewHarness},
    views::{label, task_raw},
};
#[path = "rules/tests.rs"]
mod rules;

fn add() -> Query<'static> {
    Query::new().name("Add line").role(Role::Button)
}

fn source(app: &App) -> Option<String> {
    app.writer
        .as_ref()
        .map(|writer| writer.session.model().document().source().to_owned())
}

#[test]
fn absent_present_replaced_and_removed_children_reject_retired_actions() {
    let first = project(recite_writer_model::FIXTURE).unwrap();
    let second =
        project(&recite_writer_model::FIXTURE.replace("Would you tell me", "New writer asks"))
            .unwrap();
    let mut mounted = ViewHarness::with_params(
        App::empty(),
        writer_slot,
        TestHarnessParams::DEFAULT.with_size((900, 650)),
    );
    assert!(mounted.try_get(add()).is_none());
    mounted.state_mut().writer = Some(open(&first).unwrap());
    mounted.settle();
    // A press queued as the window replaces its Writer reaches the slot before the rebuild that
    // replaces its child, and is retired there rather than applied to the new Writer.
    // The replacement could take the edit, which it would hand to navigation here: its
    // navigation is ready, as a Writer's is once its worker starts.
    let mut replacement = open(&second).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut jobs) = unbounded_channel();
    replacement.navigation.sender = Some(sender);
    replacement.navigation.runtime = Some(runtime.handle().clone());
    let press = mounted.get(add());
    mounted.harness_mut().accessibility_click_on(press);
    mounted.state_mut().writer = Some(replacement);
    let before = source(mounted.state());
    mounted.settle();
    assert!(jobs.try_recv().is_err(), "the replacement started no edit");
    assert_eq!(source(mounted.state()), before);
    assert!(mounted.try_get(add()).is_some());
    mounted.state_mut().writer = None;
    mounted.settle();
    assert!(mounted.try_get(add()).is_none());
}

/// A child whose task reports to the Writer, as a Writer's workers do, keeping each proxy it
/// is built with.
fn reporting(
    proxies: Arc<Mutex<Vec<MessageProxy<String>>>>,
) -> impl WidgetView<Writer, Widget: Sized> + use<> {
    fork(
        label("Reporting"),
        task_raw(
            move |proxy, _: &mut Writer| {
                proxies.lock().unwrap().push(proxy);
                async {}
            },
            |writer: &mut Writer, report: String| writer.status = report,
        ),
    )
}

#[test]
fn a_late_report_from_a_retired_child_does_not_reach_the_same_writer_s_new_child() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let proxies = Arc::new(Mutex::new(Vec::new()));
    let mut mounted = ViewHarness::new(App::with_writer(open(&directory).unwrap()), {
        let proxies = proxies.clone();
        move |app: &mut App| WriterSlot {
            key: app.writer.as_ref().map(|writer| writer.window),
            child: app.writer.as_ref().map(|_| reporting(proxies.clone())),
        }
    });
    // The same Writer leaves and returns, so only the child it is shown through is new.
    let writer = mounted.state_mut().writer.take();
    mounted.settle();
    mounted.state_mut().writer = writer;
    mounted.settle();
    let built = proxies.lock().unwrap().clone();
    let [retired, current] = &built[..] else {
        panic!("the child is built for each time the Writer is shown: {built:?}");
    };
    let before = mounted.state().writer.as_ref().unwrap().status.clone();
    retired.message("retired".into()).unwrap();
    mounted.settle();
    assert_eq!(mounted.state().writer.as_ref().unwrap().status, before);
    current.message("current".into()).unwrap();
    mounted.settle();
    assert_eq!(mounted.state().writer.as_ref().unwrap().status, "current");
}

#[test]
fn copy_link_dispatches_the_exact_escaped_location_through_the_native_clipboard_context() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let path = directory.path().join("scène & notes.recite");
    std::fs::write(&path, recite_writer_model::FIXTURE).unwrap();
    let mut writer = open(&directory).unwrap();
    writer.session.project_mut().unwrap().switch(&path).unwrap();
    writer.change(|model| {
        model.set_draft("Private draft stays out of links.".into());
        Ok(())
    });
    let expected = writer.current_location();
    let before = writer.session.model().recovery();
    let mut mounted = ViewHarness::with_params(
        App::with_writer(writer),
        writer_slot,
        TestHarnessParams::DEFAULT.with_size((1280, 800)),
    );
    let copy = mounted.get(Query::new().name("Copy link").role(Role::Button));
    mounted.harness_mut().accessibility_click_on(copy);
    mounted.settle();
    let writer = mounted.state().writer.as_ref().unwrap();
    assert_eq!(writer.status, "Link sent to clipboard.");
    assert_eq!(writer.session.model().recovery(), before);
    let link = mounted.harness().clipboard_contents();
    assert_eq!(link, format!("recite://writer{expected}"));
    assert_eq!(
        link.parse::<recite_writer_session::location::Location>()
            .unwrap(),
        expected
    );
    assert!(!link.contains("Private"));
}
