#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the window heights tried are small and positive"
)]
use super::*;
use crate::tests::support::writer::mount_writer_with;
use recite_writer_session::map::topology::NodeIndex;
use std::fmt::Write as _;
use xilem::masonry::testing::TestHarnessParams;
use xilem::masonry::{core::WindowEvent, kurbo};

#[test]
fn large_scene_mounts_only_visible_neighbourhood_and_camera_changes_reuse_the_graph() {
    for count in [512, 2048] {
        let source = linear_scene(count);
        let mut fixture = fixture_source(&source).unwrap();
        let writer = fixture.writer;
        let graph = writer.map.scene(&writer).unwrap().projection.graph.clone();
        let mut mounted =
            mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 750)));
        mounted.settle();
        // Preserve the measured canvas workload independently of toolbar reflow.
        let height = mounted
            .state()
            .map
            .scene(mounted.state())
            .unwrap()
            .viewport
            .1;
        mounted
            .harness_mut()
            .process_window_event(WindowEvent::Resize(
                (1280, (750. + 496. - height).round() as u32).into(),
            ));
        mounted.settle();
        // The view's own nodes, without the window that holds it.
        let page = mounted.root_widget().id();
        let mut pending = vec![support::access_node(mounted.harness(), page).unwrap()];
        let mut nodes = 0;
        let mut roles = std::collections::BTreeMap::new();
        let mut names = Vec::new();
        while let Some(node) = pending.pop() {
            nodes += 1;
            *roles.entry(format!("{:?}", node.role())).or_insert(0) += 1;
            if let Some(label) = node.label() {
                names.push(label);
            }
            pending.extend(node.children());
        }
        let scene = mounted.state().map.scene(mounted.state()).unwrap();
        // This cost case retains its approximately 500px canvas workload.
        // Larger windows expose more cards and are exercised separately below.
        assert!(
            (490. ..=500.).contains(&scene.viewport.1),
            "{:?}",
            scene.viewport
        );
        assert_eq!(scene.scope.as_ref().unwrap().node_indices.len(), 80);
        assert_eq!(scene.projection.graph.blocks.len(), count);
        // Bound the visible neighbourhood together with its native navigation controls; each of
        // the five segments carries a decorative focus-ring container, the document one inert
        // container that a modal surface disables, and each beat row the sidebar's scrolling beat
        // list builds (those in view and one past them) the container that turns its
        // double-click into an in-place rename, with the stack that lays the list's scroll thumb
        // over it and the thumb's two boxes, and the column that keeps the scene search above the
        // scrolled scene list, and each mounted card the container that paints its printer's
        // marks, and the card past the viewport's edge mounted for a screen reader to step to.
        // Chrome costs are fixed; the mounted-card bound below scales.
        assert!(
            nodes <= 279,
            "bounded Map mounted {nodes} accessibility nodes: {roles:?}; {names:?}"
        );
        assert!(scene.mounted_indices().count() <= 4);
        println!(
            "{count} beats: {nodes} accessible nodes, {} mounted cards",
            scene.mounted_indices().count()
        );
        {
            let scene = mounted.state_mut().map_scene_mut().unwrap();
            scene.whole = true;
            scene.reconcile_selection();
        }
        mounted.state_mut().fit_map();
        mounted.settle();
        assert_eq!(
            mounted
                .state()
                .map
                .scene(mounted.state())
                .unwrap()
                .mounted_indices()
                .count(),
            0
        );
        let tree = mounted.harness().access_tree();
        let mut pending = vec![tree.state().root()];
        let mut overview_nodes = 0;
        while let Some(node) = pending.pop() {
            overview_nodes += 1;
            pending.extend(node.children());
        }
        assert!(
            overview_nodes <= 240,
            "whole-scene overview mounted {overview_nodes} nodes"
        );
        println!(
            "{count} beats in whole-scene Fit: {overview_nodes} accessible nodes, no prose cards"
        );
        let middle = count / 2;
        let point = mounted
            .state()
            .map
            .scene(mounted.state())
            .unwrap()
            .overview_bounds(NodeIndex::new(middle))
            .center();
        mounted.state_mut().select_overview_beat(point);
        assert_eq!(
            mounted.state().map_selected(),
            Some(format!("beat_{middle}").as_str())
        );
        assert_eq!(
            mounted.state().map.scene(mounted.state()).unwrap().detail(),
            Detail::Dialogue
        );
        assert!(
            mounted
                .state()
                .map
                .scene(mounted.state())
                .unwrap()
                .mounted_indices()
                .count()
                // Four rows in view and a beat either side of them.
                <= 6
        );
        mounted.state_mut().zoom_map(1.2);
        mounted
            .state_mut()
            .map_input(Source::Viewport, Input::Pan(kurbo::Vec2::new(30., -40.)));
        mounted
            .state_mut()
            .map_input(Source::Viewport, Input::Begin(Point::ORIGIN));
        for step in 0..64 {
            mounted.state_mut().map_input(
                Source::Viewport,
                Input::Move(Point::new(0., -f64::from(step) * 3_200.)),
            );
            // Four rows can intersect the 160px overscan at 1.2x, plus the selected card
            // retained independently of its visibility, and a beat either side of each.
            assert!(
                mounted
                    .state()
                    .map
                    .scene(mounted.state())
                    .unwrap()
                    .mounted_indices()
                    .count()
                    <= 9
            );
        }
        mounted.state_mut().cancel_map_gesture();
        assert!(Arc::ptr_eq(
            &graph,
            &mounted
                .state()
                .map
                .scene(mounted.state())
                .unwrap()
                .projection
                .graph
        ));
        assert!(fixture.jobs.try_recv().is_err());
    }
}

#[test]
fn allocated_map_canvas_grows_with_the_window_and_exposes_more_of_the_scene() {
    let mut fixture = fixture_source(&linear_scene(20)).unwrap();
    let writer = fixture.writer;
    let mut mounted = mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 750)));
    mounted.settle();
    let initial = mounted.state().map.scene(mounted.state()).unwrap().viewport;
    let initial_cards = mounted
        .state()
        .map
        .scene(mounted.state())
        .unwrap()
        .mounted_indices()
        .count();
    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((1280, 1100).into()));
    mounted.settle();
    let expanded = mounted.state().map.scene(mounted.state()).unwrap().viewport;
    assert_eq!(expanded.0, initial.0);
    assert!(
        approx::abs_diff_eq!(expanded.1 - initial.1, 350., epsilon = 1.),
        "{initial:?} -> {expanded:?}"
    );
    assert_eq!(
        mounted
            .state()
            .map
            .scene(mounted.state())
            .unwrap()
            .projection
            .graph
            .blocks
            .len(),
        20
    );
    assert!(
        mounted
            .state()
            .map
            .scene(mounted.state())
            .unwrap()
            .mounted_indices()
            .count()
            > initial_cards
    );
    assert!(fixture.jobs.try_recv().is_err());
}

pub(super) fn linear_scene(count: usize) -> String {
    let mut source = String::new();
    for index in 0..count {
        let _ = write!(
            source,
            ":: beat_{index}{}\n> @line_{index}\n  Dialogue for beat {index}.\n-> {}\n",
            if index == 0 { " default" } else { "" },
            if index + 1 == count {
                "END".into()
            } else {
                format!("beat_{}", index + 1)
            }
        );
    }
    source
}

#[test]
fn panning_across_mount_boundaries_retains_surviving_native_cards() {
    let source = linear_scene(128);
    let mut fixture = fixture_source(&source).unwrap();
    let mut writer = fixture.writer;
    writer.map_scene_mut().unwrap().selected = Some("beat_10".into());
    let graph = writer.map.scene(&writer).unwrap().projection.graph.clone();
    let positions = writer
        .map
        .scene(&writer)
        .unwrap()
        .projection
        .positions
        .clone();
    let mut mounted = mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1280, 1000)));
    mounted.settle();
    let selected = native::named(mounted.harness(), "beat_10");
    let initially_mounted = mounted
        .state()
        .map
        .scene(mounted.state())
        .unwrap()
        .mounted_indices()
        .collect::<Vec<_>>();
    for _ in 0..32 {
        mounted
            .state_mut()
            .map_input(Source::Viewport, Input::Pan(kurbo::Vec2::new(0., -32.)));
        mounted.settle();
        let scene = mounted.state().map.scene(mounted.state()).unwrap();
        assert_eq!(
            native::named(mounted.harness(), "beat_10"),
            selected,
            "a surviving card must not remount when its vector slot changes"
        );
        // A one-row toolbar leaves this 1280×1000 window room for seven cards; the beats either
        // side of them and of the selected card, once it is out of view, mount for assistive
        // technology to step to.
        assert!(
            scene.mounted_indices().count() <= 11,
            "mount work stays bounded by this fixed viewport"
        );
        assert!(Arc::ptr_eq(&graph, &scene.projection.graph));
        assert!(Arc::ptr_eq(&positions, &scene.projection.positions));
    }
    assert_ne!(
        mounted
            .state()
            .map
            .scene(mounted.state())
            .unwrap()
            .mounted_indices()
            .collect::<Vec<_>>(),
        initially_mounted
    );
    assert!(fixture.jobs.try_recv().is_err());
    assert_eq!(mounted.state().session.model().document().source(), source);
    assert!(!mounted.state().session.model().document().can_undo());
}
