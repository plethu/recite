use crate::tests::support::mounted::Drive;
use crate::tests::support::writer::{Writing, mount_writer};
use crate::{
    Writer,
    tests::support::{finish_navigation, open, project},
};
use recite_writer_model::View;
use tokio::sync::mpsc;

const SOURCE: &str = ":: first default\n> @ffee6p8\n  First.\n? @rthh7ab\n  Where?\n  -> second\n:: second\n> @bqyvpqq\n  Second.\n-> END\n";

fn pinned_text(writer: &Writer) -> String {
    format!(
        "{:?}",
        writer
            .reading_context
            .pinned
            .as_ref()
            .unwrap()
            .snapshot
            .block()
    )
}

#[test]
fn pin_applies_outgoing_text_and_remains_a_snapshot_through_navigation() {
    let directory = project(SOURCE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().change(|model| {
        model.set_draft("Accepted greeting.".into());
        Ok(())
    });
    mounted.click(&["Pin reference"]);
    assert!(!mounted.state().session.model().has_draft());
    let pinned = pinned_text(mounted.state());
    assert!(pinned.contains("Accepted greeting."));
    mounted.state_mut().trial.visible = true;
    mounted.click(&["second · end"]);
    assert!(
        !mounted.state().trial.visible,
        "choosing a beat must reveal its writing"
    );
    assert_eq!(
        mounted.state().session.model().view(),
        &View::Block("second".into())
    );
    assert_eq!(pinned_text(mounted.state()), pinned);
    mounted.click(&["Hide reference"]);
    assert!(
        mounted
            .state()
            .reading_context
            .pinned
            .as_ref()
            .unwrap()
            .collapsed
    );
    mounted.click(&["Unpin reference"]);
    assert!(mounted.state().reading_context.pinned.is_none());
}

#[test]
fn the_heading_pin_is_a_pressed_toggle_that_unpins_its_own_beat() {
    let directory = project(SOURCE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    assert!(mounted.is_toggled("Pin reference", false));
    mounted.click(&["Pin reference"]);
    assert!(mounted.state().reading_context.pinned.is_some());
    assert!(mounted.is_toggled("Pin reference", true));
    mounted.click(&["Pin reference"]);
    assert!(mounted.state().reading_context.pinned.is_none());
}

#[test]
fn invalid_and_superseded_pin_requests_preserve_the_previous_reference() {
    let directory = project(SOURCE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.click(&["Pin reference"]);
    let original = pinned_text(mounted.state());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut jobs) = mpsc::unbounded_channel();
    mounted.state_mut().navigation.sender = Some(sender);
    mounted.state_mut().navigation.runtime = Some(runtime.handle().clone());
    mounted.state_mut().change(|model| {
        model.set_draft("-> syntax".into());
        Ok(())
    });
    // A fresh capture of the pinned beat (the heading's toggle would unpin it instead).
    mounted.state_mut().pin_reference();
    finish_navigation(mounted.state_mut(), &mut jobs).unwrap();
    assert_eq!(mounted.state().session.model().draft(), "-> syntax");
    assert_eq!(pinned_text(mounted.state()), original);

    mounted.state_mut().change(|model| {
        model.set_draft("Captured greeting.".into());
        Ok(())
    });
    mounted.state_mut().pin_reference();
    let completed = jobs.try_recv().unwrap().execute();
    mounted.state_mut().change(|model| {
        model.set_draft("Newer greeting.".into());
        Ok(())
    });
    drop(mounted.state_mut().accept_navigation(completed));
    assert_eq!(mounted.state().session.model().draft(), "Newer greeting.");
    assert_eq!(pinned_text(mounted.state()), original);
    assert!(!mounted.state().navigation.busy());
    assert!(jobs.try_recv().is_err());
    mounted.state_mut().pin_reference();
    finish_navigation(mounted.state_mut(), &mut jobs).unwrap();
    assert!(pinned_text(mounted.state()).contains("Newer greeting."));
}

#[test]
fn destination_preview_leaves_an_invalid_draft_open_and_edit_uses_normal_admission() {
    let directory = project(SOURCE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().change(|model| {
        model.set_draft("-> syntax".into());
        Ok(())
    });
    let view = mounted.state().session.model().view().clone();
    let rows = mounted.state().reading.rows.clone();
    mounted.click(&["→ second"]);
    assert!(mounted.state().destination_expanded("second"));
    assert_eq!(mounted.state().session.model().view(), &view);
    assert_eq!(mounted.state().session.model().draft(), "-> syntax");
    assert!(std::sync::Arc::ptr_eq(&rows, &mounted.state().reading.rows));
    assert!(mounted.texts().iter().any(|text| text == "Second."));
    mounted.click(&["Edit second"]);
    assert_eq!(mounted.state().session.model().view(), &view);
    assert_eq!(mounted.state().session.model().draft(), "-> syntax");
    assert!(mounted.is_expanded("→ second", true));
    mounted.click(&["→ second"]);
    assert!(!mounted.state().destination_expanded("second"));
}
