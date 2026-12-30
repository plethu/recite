use super::*;
use crate::tests::support::writer::{Writing, mount_writer};
use recite_writer_model::View;
use recite_writer_session::{FileError, ProjectSession};
pub(crate) mod gallery;
#[path = "tests/keyed/tests.rs"]
mod keyed;
#[path = "tests/navigation/tests.rs"]
mod navigation;
pub(crate) mod support;
use std::fs;
use support::{open, project};

#[test]
fn examples_preserve_drafts_and_offer_explicit_temporary_close_without_file_actions() {
    let writer = Writer::from_session(session::Session::examples().unwrap(), None);
    let mut mounted = mount_writer(writer);
    mounted.click(&["last_tram_linear"]);
    mounted.state_mut().change(|model| {
        model.set_draft("Temporary draft.".into());
        Ok(())
    });
    mounted.click(&["relay_hub", "last_tram_linear"]);
    assert_eq!(mounted.state().session.model().draft(), "Temporary draft.");
    let names = mounted.texts();
    assert!(
        !names
            .iter()
            .any(|name| matches!(name.as_str(), "Save file" | "Save all" | "Open in editor"))
    );
    mounted.state_mut().request_close();
    let names = mounted.texts();
    assert!(
        names
            .iter()
            .any(|name| name == "Close and discard example changes")
    );
    assert!(!names.iter().any(|name| name == "Close and keep recovery"));
    mounted.click(&["Keep editing"]);
    assert_eq!(mounted.state().session.model().draft(), "Temporary draft.");
}

#[test]
fn unsaved_close_requires_a_decision_and_keeps_a_reopenable_draft() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let mut writer = open(&directory).unwrap();
    writer.change(|model| {
        model.set_draft("Keep this draft.".into());
        Ok(())
    });
    let selected = writer.session.model().view().clone();
    writer.native_field_focus(Some(crate::attention::EditingTarget::passage(
        &writer,
        "missing".into(),
    )));
    assert_eq!(writer.session.model().view(), &selected);
    writer.request_close();
    assert_eq!(writer.phase(), Phase::ConfirmClose);
    assert!(writer.keep_running());
    writer.close_with_recovery();
    assert!(!writer.keep_running());
    drop(writer);
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    assert_eq!(mounted.state().session.model().draft(), "Keep this draft.");
    support::save(mounted.state_mut()).unwrap();
    assert!(!mounted.state().session.dirty());
    mounted.state_mut().request_close();
    assert_eq!(mounted.state().phase(), Phase::ConfirmExit);
    mounted.click(&["Close Writer"]);
    assert!(!mounted.state().keep_running());
    assert!(
        fs::read_to_string(directory.path().join("scene.recite"))
            .unwrap()
            .contains("Keep this draft.")
    );
}

#[test]
fn save_conflict_stays_open_and_reload_preserves_the_local_work() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().change(|model| {
        model.set_draft("My work.".into());
        Ok(())
    });
    fs::write(
        directory.path().join("scene.recite"),
        ":: scene default\n->\n",
    )
    .unwrap();
    support::save(mounted.state_mut()).unwrap();
    assert!(mounted.state().status.contains("changed on disk"));
    assert!(mounted.state().keep_running());
    mounted.click(&["Workspace"]);
    mounted.click_in("Document actions menu", &["Reload (keep recovery copy)"]);
    assert_eq!(mounted.state().session.model().view(), &View::Source);
    assert!(mounted.state().status.contains("previous work preserved"));
    mounted.click(&["Workspace"]);
    mounted.click_in("Document actions menu", &["Reload (keep recovery copy)"]);
    assert!(mounted.state().status.contains("previous work preserved"));
    fs::remove_file(directory.path().join("recite.project.toml")).unwrap();
    mounted.click(&["Workspace"]);
    mounted.click_in("Document actions menu", &["Reload (keep recovery copy)"]);
    assert_ne!(mounted.state().status, "Reloaded from disk");
}

#[test]
fn manuscript_and_close_decisions_have_native_accessible_names() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    assert!(mounted.texts().iter().any(|label| label == "Manuscript"));
    mounted.state_mut().change(|model| {
        model.set_draft("Draft".into());
        Ok(())
    });
    mounted.state_mut().request_close();
    let labels = mounted.texts();
    for name in [
        "Keep editing",
        "Save all and close",
        "Close and keep recovery",
    ] {
        assert!(labels.iter().any(|label| label == name), "missing {name}");
    }
}

#[test]
fn malformed_source_offers_external_repair_without_an_editable_manuscript() {
    let directory = project(":: scene default\n->\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    let labels = mounted.texts();
    assert!(!labels.iter().any(|label| label == "Manuscript"));
    assert!(labels.iter().any(|label| label == "Open in editor"));
    assert!(labels.iter().any(|label| label == "SOURCE NEEDS REPAIR"));
}

#[test]
fn native_view_actions_apply_discard_undo_and_guard_save() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    let original = mounted.state().session.model().draft().to_owned();
    mounted.state_mut().change(|model| {
        model.set_draft("Accepted.".into());
        Ok(())
    });
    mounted.click(&["Workspace", "Apply draft", "Undo applied"]);
    assert_eq!(mounted.state().session.model().draft(), original);
    mounted.click(&["Workspace"]);
    mounted.click_in("Document actions menu", &["Redo applied"]);
    assert_eq!(mounted.state().session.model().draft(), "Accepted.");
    mounted.state_mut().change(|model| {
        model.set_draft("Discard this.".into());
        Ok(())
    });
    mounted.click(&[
        "Workspace",
        "Discard draft",
        "Workspace",
        "Close",
        "Keep editing",
    ]);
    assert_eq!(mounted.state().phase(), Phase::Writing);
    assert_eq!(mounted.state().session.model().draft(), "Accepted.");
    mounted.click(&["Workspace", "Close", "Save all and close"]);
    assert!(!mounted.state().keep_running());
    assert!(
        fs::read_to_string(directory.path().join("scene.recite"))
            .unwrap()
            .contains("Accepted.")
    );
}

#[test]
fn native_application_keeps_the_document_lease_and_uses_the_selected_window_identity() {
    use std::{cell::Cell, rc::Rc, sync::Arc};
    use xilem::core::{ProxyError, RawProxy, SendMessage, View as _, ViewId};

    #[derive(Debug)]
    struct OfflineProxy;
    impl RawProxy for OfflineProxy {
        fn send_message(&self, _: Arc<[ViewId]>, _: SendMessage) -> Result<(), ProxyError> {
            Err(ProxyError::DriverFinished)
        }
        fn dyn_debug(&self) -> &dyn std::fmt::Debug {
            self
        }
    }

    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut app = app::App::with_writer(writer);
    let window_id = app.window_id();
    let mut ctx = xilem::ViewCtx::new(
        Arc::new(OfflineProxy),
        Arc::new(tokio::runtime::Runtime::new().unwrap()),
    );
    let (window, _) = app::window(&mut app).build(&mut ctx, &mut app);
    assert_eq!(window.0.id, window_id);
    let params = crate::native_host::application(
        app,
        app::window,
        |app| app.keep_running(),
        Rc::new(Cell::new(false)),
    );
    assert!(matches!(
        ProjectSession::open(directory.path(), None),
        Err(FileError::RecoveryInUse)
    ));
    drop(params);
    assert!(open(&directory).is_ok());
}

#[test]
fn ordinary_exit_preference_does_not_weaken_unsaved_work_protection() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().request_close();
    assert_eq!(mounted.state().phase(), Phase::ConfirmExit);
    assert!(mounted.texts().iter().any(|label| label == "Close Writer"));
    mounted.click(&["Keep editing"]);
    mounted.state_mut().config.writer.confirm_exit = false;
    mounted.state_mut().change(|model| {
        model.set_draft("Still protected.".into());
        Ok(())
    });
    mounted.state_mut().request_close();
    assert_eq!(mounted.state().phase(), Phase::ConfirmClose);
    mounted.click(&["Keep editing", "Workspace", "Discard draft"]);
    mounted
        .state_mut()
        .session
        .project_mut()
        .unwrap()
        .checkpoint()
        .unwrap();
    mounted.state_mut().request_close();
    assert!(!mounted.state().keep_running());
    assert!(
        !fs::read_to_string(directory.path().join("scene.recite"))
            .unwrap()
            .contains("Still protected.")
    );
}
