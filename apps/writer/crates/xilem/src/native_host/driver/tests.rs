use super::*;
use xilem::masonry::{
    core::{Widget, keyboard::Key},
    testing::TestHarness,
    theme,
    widgets::Button,
};

#[test]
fn suspending_with_space_held_disarms_the_button_until_a_fresh_press() {
    let mut harness = TestHarness::create(
        theme::default_property_set(),
        Button::with_text("Save").prepare(),
    );
    harness.focus_on(harness.root_tag());
    let space = Key::Character(" ".into());
    harness.process_text_event(TextEvent::key_down(space.clone()));
    assert!(harness.root_widget().ctx().is_active());

    suspend(&mut Keyboard::default(), harness.render_root());
    assert!(!harness.root_widget().ctx().is_active());
    harness.process_text_event(TextEvent::WindowFocusChange(true));
    harness.process_text_event(TextEvent::key_up(space.clone()));
    assert!(harness.pop_action_erased().is_none());

    harness.process_text_event(TextEvent::key_down(space.clone()));
    harness.process_text_event(TextEvent::key_up(space));
    assert_eq!(harness.pop_action_erased().unwrap().1, harness.root_id());
}
