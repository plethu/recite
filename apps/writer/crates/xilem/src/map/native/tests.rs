use super::*;
use crate::tests::support::writer::mount_writer_with;
use xilem::masonry::core;
use xilem::masonry::testing::TestHarnessParams;
use xilem::masonry::{
    accesskit::{Action, ActionRequest, Role, TreeId},
    core::{
        TextEvent, WidgetId,
        keyboard::{Key, KeyState, KeyboardEvent, NamedKey},
    },
    kurbo::Vec2,
    testing::TestHarness,
    widgets::Passthrough,
};

pub(super) fn named(harness: &TestHarness<Passthrough>, text: &str) -> WidgetId {
    let tree = harness.access_tree();
    let mut pending = vec![tree.state().root()];
    let mut raw = None;
    while let Some(node) = pending.pop() {
        if node.role() == Role::Button && node.label().is_some_and(|label| label.starts_with(text))
        {
            raw = Some(node.locate().0.0);
            break;
        }
        pending.extend(node.children());
    }
    let mut pending = vec![harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if raw == Some(widget.id().to_raw()) {
            return widget.id();
        }
        pending.extend(widget.children());
    }
    panic!("Missing button {text}");
}
fn key(harness: &mut TestHarness<Passthrough>, key: NamedKey) {
    for state in [KeyState::Down, KeyState::Up] {
        harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
            state,
            key: Key::Named(key),
            ..KeyboardEvent::default()
        }));
    }
}

#[test]
fn arrows_focus_reveal_the_whole_destination_card_and_enter_opens_that_beat() {
    for scale in [100, 200] {
        focus_destination(scale);
    }
}
fn focus_destination(scale: u16) {
    let mut fixture = fixture().unwrap();
    let mut writer = fixture.writer;
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(recite_config::WriterPresentationField::UiScale, scale)
        .unwrap();
    writer.configure(config);
    writer.zoom_map(1.2);
    let mut mounted = mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 720)));
    let first = named(mounted.harness(), "start");
    let target = mounted.harness_mut().make_dyn_tag_for_widget(first);
    mounted.harness_mut().focus_on(target);
    mounted.settle();
    key(mounted.harness_mut(), NamedKey::ArrowDown);
    mounted.settle();
    assert_eq!(mounted.state().map_selected(), Some("later"));
    assert_eq!(
        mounted.harness().focused_widget_id(),
        Some(named(mounted.harness(), "later"))
    );
    assert!(
        mounted
            .state()
            .map
            .scene(mounted.state())
            .unwrap()
            .focus
            .is_none()
    );
    for title in ["later", "Move later"] {
        let widget = mounted
            .harness()
            .get_widget_with_id(named(mounted.harness(), title));
        let bounds = widget
            .ctx()
            .window_transform()
            .transform_rect_bbox(widget.ctx().border_box());
        assert!(
            bounds.y0 >= -0.01 && bounds.y1 <= 720.01,
            "{title} at scale {scale}: {bounds:?}"
        );
    }
    key(mounted.harness_mut(), NamedKey::Enter);
    mounted.settle();
    support::finish_navigation(mounted.state_mut(), &mut fixture.jobs).unwrap();
    assert_eq!(
        mounted
            .state()
            .session
            .model()
            .selected_block()
            .unwrap()
            .as_deref(),
        Some("later")
    );
    assert_eq!(mounted.state().map.workspace, Workspace::Split);
}

#[test]
fn pointer_capture_survives_a_card_leaving_the_viewport_and_returning() {
    let mut fixture = fixture().unwrap();
    let writer = fixture.writer;
    let mut mounted = mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 1000)));
    let grip = named(mounted.harness(), "Move start");
    let widget = mounted.harness().get_widget_with_id(grip);
    let bounds = widget
        .ctx()
        .window_transform()
        .transform_rect_bbox(widget.ctx().border_box());
    mounted.harness_mut().mouse_move(bounds.center());
    mounted
        .harness_mut()
        .mouse_button_press(Some(xilem::views::PointerButton::Primary));
    mounted.settle();
    assert_eq!(mounted.harness().pointer_capture_target_id(), Some(grip));
    mounted.harness_mut().mouse_move(Point::new(4000., 4000.));
    mounted.settle();
    assert_eq!(mounted.harness().pointer_capture_target_id(), Some(grip));
    mounted.harness_mut().mouse_move(Point::new(600., 400.));
    mounted.settle();
    assert_eq!(mounted.harness().pointer_capture_target_id(), Some(grip));
    key(mounted.harness_mut(), NamedKey::Escape);
    mounted.settle();
    assert_eq!(mounted.harness().pointer_capture_target_id(), None);
    assert!(matches!(
        mounted.state().map.scene(mounted.state()).unwrap().gesture,
        Gesture::Idle
    ));
    assert!(fixture.jobs.try_recv().is_err());
}

#[test]
fn only_a_successful_primary_double_click_renames_the_clicked_card_in_place() {
    use crate::workspaces::rename::inline::Place;
    use xilem::masonry::{
        core::{PointerButtonEvent, PointerEvent, PointerState},
        dpi::PhysicalPosition,
    };
    use xilem::views::PointerButton;
    for (button, count, inside, renames) in [
        (PointerButton::Primary, 1, true, false),
        (PointerButton::Primary, 2, true, true),
        (PointerButton::Secondary, 2, true, false),
        (PointerButton::Primary, 2, false, false),
    ] {
        let mut fixture = fixture().unwrap();
        let writer = fixture.writer;
        let mut mounted =
            mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 1000)));
        mounted.settle();
        let id = named(mounted.harness(), "later · end");
        let widget = mounted.harness().get_widget_with_id(id);
        let bounds = widget
            .ctx()
            .window_transform()
            .transform_rect_bbox(widget.ctx().border_box());
        let point = bounds.center();
        for down in [true, false] {
            let position = if down || inside {
                point
            } else {
                Point::new(4000., 4000.)
            };
            mounted.harness_mut().mouse_move(position);
            let event = PointerButtonEvent {
                pointer: core::PointerInfo {
                    pointer_id: Some(core::PointerId::PRIMARY),
                    pointer_type: core::PointerType::Mouse,
                    persistent_device_id: None,
                },
                button: Some(button),
                state: PointerState {
                    position: PhysicalPosition::new(position.x, position.y),
                    count,
                    ..PointerState::default()
                },
            };
            mounted.harness_mut().process_pointer_event(if down {
                PointerEvent::Down(event)
            } else {
                PointerEvent::Up(event)
            });
        }
        mounted.settle();
        let renaming = mounted
            .state()
            .inline_rename()
            .map(|inline| (inline.beat.clone(), inline.place));
        assert_eq!(
            renaming,
            renames.then(|| ("later".to_owned(), Place::Card)),
            "{button:?}, count={count}, inside={inside}"
        );
        // A double-click no longer opens the script; Enter and Open script do.
        assert_ne!(mounted.state().map.workspace, Workspace::Split);
        let tree = mounted.harness().access_tree();
        let mut pending = vec![tree.state().root()];
        let mut field = false;
        while let Some(node) = pending.pop() {
            field |= node.label().as_deref() == Some("New beat id");
            pending.extend(node.children());
        }
        assert_eq!(field, renames, "the card's title becomes the field");
        assert!(fixture.jobs.try_recv().is_err());
    }
}

#[test]
fn assistive_technology_reaches_a_card_past_the_viewport_s_edge_and_brings_it_into_view() {
    let fixture = fixture().unwrap();
    let mut writer = fixture.writer;
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(recite_config::WriterPresentationField::UiScale, 200)
        .unwrap();
    writer.configure(config);
    writer.zoom_map(1.2);
    let mut mounted = mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 720)));
    mounted.settle();
    let selected = mounted.state().map_selected().map(str::to_owned);
    // The map viewport, and each mounted card with the button a screen reader lands on inside
    // it and whether the card offers to be scrolled into view.
    let cards = |harness: &TestHarness<Passthrough>| {
        let tree = harness.access_tree();
        let mut pending = vec![tree.state().root()];
        let (mut viewport, mut cards) = (None, Vec::new());
        while let Some(node) = pending.pop() {
            match (node.role(), node.bounding_box()) {
                (Role::Group, Some(bounds)) if node.label().as_deref() == Some("Scene map") => {
                    viewport = Some(bounds);
                }
                (Role::ListItem, Some(bounds)) => {
                    let mut inside = node.children().collect::<Vec<_>>();
                    let mut button = None;
                    while let Some(child) = inside.pop() {
                        if child.role() == Role::Button {
                            button = Some(child.locate().0.0);
                            break;
                        }
                        inside.extend(child.children());
                    }
                    cards.push((
                        node.label().unwrap_or_default(),
                        button.expect("the card's button"),
                        bounds,
                        node.supports_action(
                            Action::ScrollIntoView,
                            &accesskit_consumer::common_filter,
                        ),
                    ));
                }
                _ => {}
            }
            pending.extend(node.children());
        }
        (viewport.expect("the map viewport"), cards)
    };
    // Pan until a mounted card lies wholly past the viewport's edge.
    let (title, node) = (0..40)
        .find_map(|_| {
            mounted
                .state_mut()
                .map_input(Source::Viewport, Input::Pan(Vec2::new(-120., 0.)));
            mounted.settle();
            let (viewport, cards) = cards(mounted.harness());
            cards
                .into_iter()
                .find(|(_, _, bounds, _)| bounds.intersect(viewport).is_empty())
                .map(|(title, button, _, scrolls)| {
                    assert!(scrolls, "{title} doesn't offer to scroll into view");
                    (title, button)
                })
        })
        .expect("a mounted card wholly past the viewport's edge");
    mounted.harness_mut().process_access_event(ActionRequest {
        action: Action::ScrollIntoView,
        target_tree: TreeId::ROOT,
        target_node: node.into(),
        data: None,
    });
    mounted.settle();
    let (viewport, cards) = cards(mounted.harness());
    let bounds = cards
        .into_iter()
        .find(|(label, ..)| *label == title)
        .map(|(_, _, bounds, _)| bounds)
        .expect("the card stays mounted");
    assert!(
        bounds.x0 >= viewport.x0
            && bounds.y0 >= viewport.y0
            && bounds.x1 <= viewport.x1
            && bounds.y1 <= viewport.y1,
        "{title}: {bounds:?} in {viewport:?}"
    );
    // Bringing a card into view reads it; only choosing it selects it.
    assert_eq!(mounted.state().map_selected().map(str::to_owned), selected);
}
