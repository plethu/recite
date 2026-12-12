#![allow(unused_imports)]
use super::super::*;
use super::*;
use crate::tests::support::native_label;
use crate::tests::support::writer::mount_writer_with;
use kurbo::Rect;
use recite_writer_session::map::layout::HEIGHT;
use xilem::masonry::testing::TestHarnessParams;
use xilem::{
    ViewCtx,
    core::View,
    masonry::{
        core::{
            TextEvent, WidgetId,
            keyboard::{Key, NamedKey},
        },
        testing::TestHarness,
        widgets::Passthrough,
    },
};

fn viewport(harness: &TestHarness<Passthrough>) -> WidgetId {
    let mut pending = vec![harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if native_label(harness, widget.id()).as_deref() == Some("Scene map") {
            return widget.id();
        }
        pending.extend(widget.children());
    }
    panic!("Map viewport");
}
#[test]
fn overview_collapse_transfers_card_focus_and_arrows_promote_back_to_a_native_card() {
    for scale in [100, 200] {
        overview_interaction(scale);
    }
}
fn overview_interaction(scale: u16) {
    let mut fixture = fixture().unwrap();
    let mut writer = fixture.writer;
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(recite_config::WriterPresentationField::UiScale, scale)
        .unwrap();
    writer.configure(config);
    let mut mounted = mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 1000)));
    mounted.settle();
    let canvas = viewport(mounted.harness());
    let start = native::named(mounted.harness(), "start");
    let target = mounted.harness_mut().make_dyn_tag_for_widget(start);
    mounted.harness_mut().focus_on(target);
    mounted.state_mut().zoom_map(0.4);
    mounted.settle();
    assert_eq!(
        mounted.state().map.scene(mounted.state()).unwrap().detail(),
        Detail::Overview
    );
    assert_eq!(mounted.harness().focused_widget_id(), Some(canvas));
    assert_eq!(mounted.state().map_selected(), Some("start"));
    if let Ok(prefix) = std::env::var("RECITE_CAPTURE_OVERVIEW") {
        mounted
            .harness_mut()
            .render()
            .save(format!("{prefix}-{scale}.png"))
            .unwrap();
    }
    mounted
        .harness_mut()
        .process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowDown)));
    mounted.settle();
    assert_eq!(
        mounted.state().map.scene(mounted.state()).unwrap().detail(),
        Detail::Dialogue
    );
    assert_eq!(
        mounted.harness().focused_widget_id(),
        Some(native::named(mounted.harness(), "later"))
    );
    let fit = native::named(mounted.harness(), "Fit");
    let target = mounted.harness_mut().make_dyn_tag_for_widget(fit);
    mounted.harness_mut().focus_on(target);
    mounted.state_mut().zoom_map(0.4);
    mounted.settle();
    assert_eq!(mounted.harness().focused_widget_id(), Some(fit));
    let selected_point = |writer: &Writer, harness: &TestHarness<Passthrough>| {
        let scene = writer.map.scene(writer).unwrap();
        let node = &scene.projection.graph.nodes[1];
        let local = Point::new(
            f64::from((node.x + node.width / 2.) * scene.camera.zoom + scene.camera.x),
            f64::from((node.y + 80.) * scene.camera.zoom + scene.camera.y),
        );
        harness.get_widget_with_id(canvas).ctx().window_transform() * local
    };
    let point = selected_point(mounted.state(), mounted.harness());
    mounted.harness_mut().mouse_move(point);
    mounted
        .harness_mut()
        .mouse_button_press(Some(xilem::view::PointerButton::Primary));
    mounted.harness_mut().mouse_move(point + (30., 0.));
    mounted
        .harness_mut()
        .mouse_button_release(Some(xilem::view::PointerButton::Primary));
    mounted.settle();
    assert_eq!(
        mounted.state().map.scene(mounted.state()).unwrap().detail(),
        Detail::Overview
    );
    let point = selected_point(mounted.state(), mounted.harness());
    mounted.harness_mut().mouse_move(point);
    mounted
        .harness_mut()
        .mouse_button_press(Some(xilem::view::PointerButton::Primary));
    mounted
        .harness_mut()
        .mouse_button_release(Some(xilem::view::PointerButton::Primary));
    mounted.settle();
    assert_eq!(
        mounted.state().map.scene(mounted.state()).unwrap().detail(),
        Detail::Dialogue
    );
    assert_eq!(
        mounted.harness().focused_widget_id(),
        Some(native::named(mounted.harness(), "later"))
    );
    assert!(fixture.jobs.try_recv().is_err());
    assert_eq!(mounted.state().session.model().document().source(), SOURCE);
}
