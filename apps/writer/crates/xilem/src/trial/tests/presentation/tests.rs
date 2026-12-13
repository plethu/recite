use super::*;
use crate::tests::support::writer::{Writing, mount_writer};

#[test]
fn returning_to_writing_hides_preview_and_accepts_unchanged_preparation_in_the_background() {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    writer.configure_trial();
    writer.trial.settings.variant = "formal".into();
    writer.return_from_trial();
    assert!(!writer.trial.visible);
    assert_eq!(writer.trial.settings.variant, "formal");
    writer.trial.settings.variant.clear();
    writer.configure_trial();
    let request = begin(&mut writer).unwrap();
    writer.return_from_trial();
    assert!(!writer.trial.visible);
    assert!(!writer.trial.settings.open);
    assert!(finish(&mut writer, request).unwrap().is_none());
    assert!(
        !writer.trial.visible,
        "background completion must not reopen Preview"
    );
    assert_eq!(
        writer.session.model().preview_page().unwrap().text,
        "Hello."
    );
}

#[test]
fn preview_configuration_and_checked_pin_preserve_the_running_position_and_snapshot() {
    let directory = project(SOURCE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    install(mounted.state_mut()).unwrap();
    mounted.click(&["Continue preview"]);
    assert!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .ended
    );
    mounted.state_mut().configure_trial();
    mounted.state_mut().return_from_trial();
    assert!(!mounted.state().trial.visible);
    mounted.state_mut().publish_reference().unwrap();
    assert!(!mounted.state().trial.visible);
    assert!(!mounted.state().trial.settings.open);
    mounted.state_mut().configure_trial();
    assert!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .ended
    );
    mounted.state_mut().show_workspace(Workspace::Script);
    assert!(!mounted.state().trial.visible);
    mounted.state_mut().configure_trial();
    assert_eq!(
        mounted
            .state()
            .reading_context
            .pinned
            .as_ref()
            .unwrap()
            .snapshot
            .block()
            .id,
        "start"
    );
    mounted.state_mut().change(|model| {
        model.set_draft("Pending prose.".into());
        Ok(())
    });
    assert!(mounted.state_mut().publish_reference().is_err());
    assert!(
        mounted.state().trial.visible,
        "a rejected pin must not hide playback"
    );
    assert!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .ended
    );
}

#[test]
fn hidden_preparation_rejects_intervening_edits_and_explicit_cancellation() {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    install(&mut writer).unwrap();
    for cancel in [false, true] {
        let request = begin(&mut writer).unwrap();
        writer.return_from_trial();
        if cancel {
            writer.trial.cancel();
        } else {
            writer.change(|model| {
                model.set_draft("Newer writing.".into());
                Ok(())
            });
        }
        assert!(matches!(
            finish(&mut writer, request).unwrap(),
            Some(Retired::Prepared(_))
        ));
        assert!(!writer.trial.visible);
        assert_eq!(
            writer.session.model().preview_page().unwrap().text,
            "Hello."
        );
        writer.change(|model| {
            model.discard();
            Ok(())
        });
    }
}
