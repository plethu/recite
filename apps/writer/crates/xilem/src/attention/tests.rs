use crate::tests::support::{
    self,
    writer::{Writing as _, mount_writer_with},
};
use crate::{Writer, map::Workspace, view};
use xilem::masonry::{
    core::{
        TextEvent, WidgetId,
        keyboard::{Key, KeyState, KeyboardEvent, Modifiers},
    },
    testing::{TestHarness, TestHarnessParams},
    widgets::{Passthrough, TextInput},
};

fn window() -> TestHarnessParams {
    TestHarnessParams::DEFAULT.with_size((1280, 720))
}
fn manuscript(harness: &TestHarness<Passthrough>) -> WidgetId {
    let mut pending = vec![harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if let Some(input) = widget.downcast::<TextInput>()
            && input.get_prop::<view::Manuscript>().0
        {
            return input.area_pod().id();
        }
        pending.extend(widget.children());
    }
    panic!("mounted manuscript");
}

#[test]
fn focused_examples_keep_the_discard_notice_visible() -> Result<(), Box<dyn std::error::Error>> {
    for scale in [100, 200] {
        let mut writer = Writer::from_session(crate::session::Session::examples()?, None);
        writer.config.writer.presentation = writer
            .config
            .writer
            .presentation
            .with_value(recite_config::WriterPresentationField::UiScale, scale)?;
        writer.toggle_focus();
        let mut mounted = mount_writer_with(writer, window());
        assert!(mounted.texts().iter().any(
            |text| text == "Temporary example · changes are discarded when this window closes"
        ));
        if let Ok(prefix) = std::env::var("RECITE_CAPTURE_FOCUS") {
            mounted
                .harness_mut()
                .render()
                .save(format!("{prefix}-temporary-{scale}.png"))?;
        }
    }
    Ok(())
}

#[test]
fn focus_stashes_surrounding_panes_and_preserves_native_field_identity_and_undo()
-> Result<(), Box<dyn std::error::Error>> {
    for scale in [100, 200] {
        for workspace in [Workspace::Script, Workspace::Map, Workspace::Split] {
            focus_lifetime(scale, workspace)?;
        }
    }
    Ok(())
}
fn focus_lifetime(scale: u16, workspace: Workspace) -> Result<(), Box<dyn std::error::Error>> {
    let directory = support::project(":: start default\n> @ffee6p8\n  First.\n-> END\n")?;
    let mut writer = support::open(&directory)?;
    writer.config.writer.presentation = writer
        .config
        .writer
        .presentation
        .with_value(recite_config::WriterPresentationField::UiScale, scale)?;
    let mut mounted = mount_writer_with(writer, window());
    let field = manuscript(mounted.harness());
    let target = mounted.harness_mut().make_dyn_tag_for_widget(field);
    mounted.harness_mut().focus_on(target);
    mounted.harness_mut().keyboard_type_chars("x");
    mounted.finish();
    let typed = mounted.state().session.model().draft().to_owned();
    assert!(typed.contains('x'));
    mounted.state_mut().map.workspace = workspace;
    let underlying = workspace;
    for focused in [true, false, true] {
        mounted.state_mut().toggle_focus();
        mounted.finish();
        let writer = mounted.state();
        assert_eq!(writer.attention.is_focused(), focused);
        assert_eq!(writer.map.workspace, underlying);
        assert_eq!(writer.session.model().draft(), typed);
        assert_eq!(manuscript(mounted.harness()), field);
        if focused && let Ok(prefix) = std::env::var("RECITE_CAPTURE_FOCUS") {
            mounted
                .harness_mut()
                .render()
                .save(format!("{prefix}-{scale}.png"))?;
        }
    }
    let target = mounted.harness_mut().make_dyn_tag_for_widget(field);
    mounted.harness_mut().focus_on(target);
    mounted
        .harness_mut()
        .process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state: KeyState::Down,
            key: Key::Character("z".into()),
            modifiers: if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
            ..KeyboardEvent::default()
        }));
    mounted.finish();
    assert_eq!(mounted.state().session.model().draft(), "First.");
    Ok(())
}
