use super::*;
use crate::Phase;
use crate::tests::support::worker::Replies as _;
use recite_writer_session::declarations::DeclarationAction;
use std::sync::{Arc, Mutex};
use xilem::{core::views::fork, testing::ViewHarness, views::label};

/// What the window showed while the worker ran: whether project jobs held it open, and its
/// declaration session's progress once it has one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    jobs_busy: bool,
    declarations: Option<(bool, bool)>,
}

#[test]
fn actual_project_worker_completes_declaration_recovery_before_releasing_close_guard() {
    let (directory, writer, _) = super::super::tests::fixture();
    let shown = Arc::new(Mutex::new(Vec::new()));
    let mut worker = ViewHarness::new(writer, {
        let shown = shown.clone();
        move |writer: &mut Writer| {
            shown.lock().unwrap().push(Shown {
                jobs_busy: writer.project_jobs_busy(),
                declarations: writer
                    .declaration_session()
                    .map(|session| (session.busy(), session.current())),
            });
            fork(label("Worker"), worker())
        }
    });
    worker
        .state_mut()
        .declaration_action(DeclarationAction::Bind(
            directory.path().join("schema.toml"),
        ));
    assert!(worker.state().project_jobs_busy());
    worker.state_mut().request_close();
    assert_eq!(worker.state().phase(), Phase::Writing);
    while worker.state().project_jobs_busy() {
        worker.reply();
    }
    let shown = shown.lock().unwrap();
    // The view rebuilds after each reply it takes, so the binding accepted with its recovery still
    // running is among what it showed, whenever the recovery's own reply arrived.
    let recovering: Vec<_> = shown
        .iter()
        .filter(|shown| shown.declarations.is_some_and(|(busy, _)| busy))
        .collect();
    assert!(!recovering.is_empty(), "{shown:?}");
    assert!(recovering.iter().all(|shown| shown.jobs_busy), "{shown:?}");
    assert_eq!(
        shown.last(),
        Some(&Shown {
            jobs_busy: false,
            declarations: Some((false, true)),
        })
    );
}
