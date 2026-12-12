use super::*;
use crate::tests::support::writer::mount_writer;
use xilem::masonry::accesskit;

#[test]
fn pending_navigation_and_reload_keep_manuscript_editable_and_expose_cancel_while_save_is_disabled()
{
    for reload in [false, true] {
        check_pending_navigation(reload);
    }
}

fn check_pending_navigation(reload: bool) {
    for scale in [100, 200] {
        // The rest of the fixture, its project and runtime, stays alive with it.
        let fixture = fixture().unwrap();
        let (mut writer, mut jobs) = (fixture.writer, fixture.jobs);
        let mut config = writer.config.clone();
        config.writer.presentation = config
            .writer
            .presentation
            .with_value(recite_config::WriterPresentationField::UiScale, scale)
            .unwrap();
        writer.configure(config);
        if reload {
            writer.reload();
        } else {
            writer.switch(&fixture.other);
        }
        let mut mounted = mount_writer(writer);
        let tree = mounted.harness().access_tree();
        let mut pending = vec![tree.state().root()];
        let (mut cancel, mut editable, mut save_disabled) = (false, false, false);
        while let Some(node) = pending.pop() {
            cancel |=
                node.label().as_deref() == Some("Cancel pending action") && !node.is_disabled();
            editable |= node.role() == accesskit::Role::MultilineTextInput && !node.is_disabled();
            save_disabled |=
                matches!(node.label().as_deref(), Some("Save file" | "Save")) && node.is_disabled();
            pending.extend(node.children());
        }
        assert!(cancel && editable && save_disabled);
        if let Ok(prefix) = std::env::var("RECITE_CAPTURE_NAVIGATION_WAIT") {
            mounted
                .harness_mut()
                .render()
                .save(if reload {
                    format!("{prefix}-reload-{scale}.png")
                } else {
                    format!("{prefix}-{scale}.png")
                })
                .unwrap();
        }
        let writer = mounted.state_mut();
        writer.cancel_navigation();
        finish_navigation(writer, &mut jobs).unwrap();
        assert_eq!(writer.session.model().document().source(), SOURCE);
    }
}
