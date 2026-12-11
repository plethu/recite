use crate::test_support as support;
use crate::workspaces::Screen;
use tokio::sync::mpsc;

#[test]
fn save_is_primary_only_for_unsaved_work_in_a_writing_view()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = support::project(":: start default\n> @ffee6p8\n  Hello.\n-> END\n")?;
    let mut writer = support::open(&directory)?;
    assert!(!writer.save_is_primary(), "clean work keeps Save tonal");
    writer.change(|model| {
        model.set_draft("Unapplied prose.".into());
        Ok(())
    });
    assert!(writer.save_is_primary());
    writer.trial.visible = true;
    assert!(!writer.save_is_primary(), "Preview keeps its own primary");
    writer.trial.visible = false;
    writer.workspaces.screen = Screen::Localisation;
    assert!(!writer.save_is_primary(), "Localise keeps its own primary");
    Ok(())
}

#[test]
fn a_save_whose_worker_has_stopped_says_so_and_leaves_the_draft()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = support::project(":: start default\n> @ffee6p8\n  Hello.\n-> END\n")?;
    let mut writer = support::open(&directory)?;
    writer.work = super::EditorWork::default();
    let (sender, receiver) = mpsc::unbounded_channel();
    drop(receiver);
    writer.work.sender = Some(sender);
    writer.change(|model| {
        model.set_draft("Unsaved prose.".into());
        Ok(())
    });
    writer.phase = crate::Phase::ConfirmClose;
    writer.save_and_build();
    assert!(
        writer.work.operation.is_none(),
        "a closing Writer starts no build"
    );
    writer.phase = crate::Phase::Writing;
    writer.save();
    assert!(writer.work.operation.is_none());
    assert!(
        writer
            .status
            .contains("The save worker stopped. Keep Writer open and retry."),
        "{}",
        writer.status
    );
    assert_eq!(writer.session.model().draft(), "Unsaved prose.");
    Ok(())
}
