use super::*;
use crate::tests::support::mounted::Drive;
use crate::tests::support::writer::{Writing, mount_writer};

#[test]
fn scene_navigation_disambiguates_equal_file_names_before_switching() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    for folder in ["one", "two"] {
        let parent = directory.path().join(folder);
        fs::create_dir(&parent).unwrap();
        fs::write(
            parent.join("scene.recite"),
            format!(":: {folder}\n-> END\n"),
        )
        .unwrap();
    }
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    let captions = mounted.texts();
    assert!(captions.iter().any(|name| name == "one/scene"));
    assert!(captions.iter().any(|name| name == "two/scene"));
    assert!(!mounted.is_expanded("two/scene", true));
    mounted.click(&["two/scene"]);
    assert_eq!(
        mounted.state().session.project().unwrap().current().path(),
        directory.path().join("two/scene.recite")
    );
    // The open scene's disclosure reports its state; its name carries no glyph.
    assert!(mounted.is_expanded("two/scene", true));
}

#[test]
fn inactive_draft_guards_window_closing_and_save_close_covers_every_open_file() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let other = directory.path().join("other.recite");
    fs::write(&other, ":: other\n> @m3ffvrt\n  Other paragraph.\n-> END\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().change(|model| {
        model.set_draft("Keep my first draft.".into());
        Ok(())
    });
    mounted.click(&["other"]);
    assert_eq!(
        mounted.state().session.project().unwrap().current().path(),
        other
    );
    assert!(!mounted.state().session.project().unwrap().current().dirty());
    mounted.click(&["Workspace", "Close"]);
    assert_eq!(mounted.state().phase(), Phase::ConfirmClose);
    mounted.click(&["Keep editing"]);
    assert_eq!(mounted.state().phase(), Phase::Writing);
    mounted.click(&["Workspace", "Close", "Save all and close"]);
    assert!(!mounted.state().keep_running());
    assert!(!mounted.state().session.dirty());
    assert!(
        fs::read_to_string(directory.path().join("scene.recite"))
            .unwrap()
            .contains("Keep my first draft.")
    );
}

#[test]
fn failed_inactive_save_keeps_the_window_open_and_displays_the_conflicting_file() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let other = directory.path().join("other.recite");
    fs::write(&other, ":: other\n-> END\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().change(|model| {
        model.set_draft("Local first draft.".into());
        Ok(())
    });
    mounted.click(&["other"]);
    fs::write(
        directory.path().join("scene.recite"),
        ":: external\n-> END\n",
    )
    .unwrap();
    mounted.click(&["Workspace", "Close", "Save all and close"]);
    assert!(mounted.state().keep_running());
    assert_eq!(mounted.state().phase(), Phase::ConfirmClose);
    assert!(mounted.state().status.contains("scene.recite"));
    assert!(mounted.state().status.contains("changed on disk"));
    mounted.click(&["Keep editing"]);
    mounted
        .state_mut()
        .switch(&directory.path().join("missing.recite"));
    assert_eq!(
        mounted.state().session.project().unwrap().current().path(),
        other
    );
}

#[test]
fn every_file_is_a_row_without_opening_unvisited_documents() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    for index in 0..12 {
        fs::write(
            directory.path().join(format!("file_{index:02}.recite")),
            format!(":: file_{index}\n-> END\n"),
        )
        .unwrap();
    }
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    let labels = mounted.texts();
    assert!(labels.iter().any(|label| label == "file_00"));
    assert!(labels.iter().any(|label| label == "file_11"));
    assert!(
        !labels
            .iter()
            .any(|label| label == "Next files" || label == "Previous files"),
        "the scene list scrolls instead of paging"
    );
    assert_eq!(
        mounted
            .state()
            .session
            .project()
            .unwrap()
            .sessions()
            .count(),
        1
    );
}
