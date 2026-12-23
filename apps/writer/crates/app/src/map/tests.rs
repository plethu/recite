// Fixtures here are shared with frontend tests through the `test-support` feature.
#![allow(unused_imports, dead_code, clippy::unwrap_used, clippy::expect_used)]
pub use super::*;
pub use crate::{navigation, test_support as support};
pub use input::Input;
pub use interaction::Source;
pub use kurbo;
pub use recite_writer_session::map::placement::load;
pub use tokio::sync::mpsc as async_mpsc;
#[path = "lifecycle/tests.rs"]
pub mod lifecycle;
#[path = "scaling/tests.rs"]
pub mod scaling;
pub const SOURCE: &str = ":: start default\n> @ffee6p8\n  At the gate.\n? @rthh7ab\n  Continue.\n  -> later\n:: later\n> @bqyvpqq\n  At the bridge.\n-> END\n";
pub struct Fixture {
    pub directory: tempfile::TempDir,
    pub writer: Writer,
    pub jobs: async_mpsc::UnboundedReceiver<navigation::worker::Job>,
    pub _runtime: tokio::runtime::Runtime,
}
pub fn fixture() -> Result<Fixture, Box<dyn std::error::Error>> {
    fixture_source(SOURCE)
}
pub fn fixture_source(source: &str) -> Result<Fixture, Box<dyn std::error::Error>> {
    fixture_project(support::project(source)?)
}
pub fn fixture_project(
    directory: tempfile::TempDir,
) -> Result<Fixture, Box<dyn std::error::Error>> {
    let mut writer = support::open(&directory)?;
    let runtime = tokio::runtime::Runtime::new()?;
    let (sender, mut jobs) = async_mpsc::unbounded_channel();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    writer.show_workspace(Workspace::Map);
    support::finish_navigation(&mut writer, &mut jobs)?;
    Ok(Fixture {
        directory,
        writer,
        jobs,
        _runtime: runtime,
    })
}

#[test]
pub fn map_prepares_accepted_graph_and_keeps_camera_work_independent_of_source_and_worker() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    let original = writer.map.scene(writer).unwrap().camera;
    let graph = writer.map.scene(writer).unwrap().projection.graph.clone();
    writer.map_input(Source::Viewport, Input::Begin(Point::new(100., 100.)));
    writer.map_input(Source::Viewport, Input::Move(Point::new(160., 140.)));
    assert_eq!(writer.map.scene(writer).unwrap().camera.x, original.x + 60.);
    writer.map_input(Source::Viewport, Input::Cancel);
    assert_eq!(writer.map.scene(writer).unwrap().camera.x, original.x);
    writer.map_input(
        Source::Viewport,
        Input::Zoom {
            factor: 1.2,
            anchor: Point::new(100., 100.),
        },
    );
    assert_eq!(writer.map.scene(writer).unwrap().camera.zoom, 1.2);
    assert!(Arc::ptr_eq(
        &graph,
        &writer.map.scene(writer).unwrap().projection.graph
    ));
    assert!(fixture.jobs.try_recv().is_err());
    assert_eq!(writer.session.model().document().source(), SOURCE);
    assert_eq!(
        std::fs::read_to_string(fixture.directory.path().join("scene.recite")).unwrap(),
        SOURCE
    );
}
#[test]
pub fn move_previews_do_not_rebuild_graph_and_cancellation_does_not_write_placement() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    let graph = writer.map.scene(writer).unwrap().projection.graph.clone();
    let old = graph.nodes[0].clone();
    writer.map_input(
        Source::Grip("start".into()),
        Input::Begin(Point::new(0., 0.)),
    );
    writer.map_input(
        Source::Grip("start".into()),
        Input::Move(Point::new(100., 80.)),
    );
    assert_eq!(
        writer.map.scene(writer).unwrap().node(NodeIndex::new(0)).x,
        old.x + 100.
    );
    assert!(Arc::ptr_eq(
        &graph,
        &writer.map.scene(writer).unwrap().projection.graph
    ));
    writer.map_input(Source::Grip("start".into()), Input::Cancel);
    assert_eq!(
        writer.map.scene(writer).unwrap().node(NodeIndex::new(0)).x,
        old.x
    );
    assert!(
        writer
            .map
            .scene(writer)
            .unwrap()
            .projection
            .positions
            .is_empty()
    );
    assert!(fixture.jobs.try_recv().is_err());
}
#[test]
pub fn placement_refresh_keeps_newer_typing_and_camera_and_uses_no_source_undo_step() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    writer.map.workspace = Workspace::Split;
    let old = writer.map.scene(writer).unwrap().projection.graph.nodes[0].clone();
    writer.map_input(
        Source::Grip("start".into()),
        Input::Direction(kurbo::Vec2::new(1., 0.)),
    );
    writer.change(|model| {
        model.set_draft("Newer manuscript text".into());
        Ok(())
    });
    writer.zoom_map(1.2);
    support::finish_navigation(writer, &mut fixture.jobs).unwrap();
    assert_eq!(writer.session.model().draft(), "Newer manuscript text");
    assert!(!writer.session.model().document().can_undo());
    assert_eq!(
        writer.map.scene(writer).unwrap().projection.graph.nodes[0].x,
        old.x + 24.
    );
    assert_eq!(writer.map.scene(writer).unwrap().camera.zoom, 1.2);
}

#[test]
pub fn composition_defers_automatic_refresh_without_losing_its_pending_request() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    writer.invalidate_map();
    let pending = writer.map.refresh.clone();
    let status = writer.status.clone();
    let preedit = writer.attention.begin_preedit();
    writer.refresh_map_if_needed();
    assert!(pending.is_some());
    assert_eq!(writer.map.refresh, pending);
    assert_eq!(writer.status, status);
    assert!(fixture.jobs.try_recv().is_err());
    drop(preedit);
    writer.refresh_map_if_needed();
    assert!(writer.map.refresh.is_none());
}

#[test]
pub fn completed_placement_write_is_reconciled_when_a_newer_script_choice_cancels_display() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    let file = recite_config::UserStateFile::new(fixture.directory.path().join("layouts.json"));
    writer.map.store = Some(Ok(file.clone()));
    let scene = writer.prepare_map(Purpose::Placement).scene;
    writer.map_input(
        Source::Grip("start".into()),
        Input::Direction(kurbo::Vec2::new(1., 0.)),
    );
    let completed = fixture.jobs.try_recv().unwrap().execute();
    let request = completed.request.clone();
    writer.show_workspace(Workspace::Script);
    drop(writer.accept_navigation(completed));
    writer.navigation_retired(&request);
    assert_eq!(writer.map.workspace, Workspace::Script);
    let cached = writer.map.scene(writer).unwrap();
    assert_eq!(*cached.projection.positions, load(&file, &scene).unwrap());
    assert!(cached.placement.is_none());
    let saved_x = cached.projection.graph.nodes[0].x;
    writer.show_workspace(Workspace::Map);
    support::finish_navigation(writer, &mut fixture.jobs).unwrap();
    writer.map_input(
        Source::Grip("start".into()),
        Input::Direction(kurbo::Vec2::new(1., 0.)),
    );
    support::finish_navigation(writer, &mut fixture.jobs).unwrap();
    assert_eq!(
        writer.map.scene(writer).unwrap().node(NodeIndex::new(0)).x,
        saved_x + 24.
    );
    assert_eq!(writer.session.model().document().source(), SOURCE);
}

#[test]
pub fn script_choice_supersedes_pending_map_preparation() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    writer.show_workspace(Workspace::Split);
    let completed = fixture.jobs.try_recv().unwrap().execute();
    let request = completed.request.clone();
    writer.show_workspace(Workspace::Script);
    drop(writer.accept_navigation(completed));
    writer.navigation_retired(&request);
    assert_eq!(writer.map.workspace, Workspace::Script);
}

#[test]
pub fn active_gesture_keeps_mount_membership_and_zoom_cancels_its_old_coordinate_origin() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    let before = writer
        .map
        .scene(writer)
        .unwrap()
        .mounted_indices()
        .collect::<Vec<_>>();
    writer.map_input(Source::Grip("start".into()), Input::Begin(Point::ORIGIN));
    writer.map_input(
        Source::Grip("start".into()),
        Input::Move(Point::new(10_000., 10_000.)),
    );
    assert_eq!(
        writer
            .map
            .scene(writer)
            .unwrap()
            .mounted_indices()
            .collect::<Vec<_>>(),
        before
    );
    writer.zoom_map(1.2);
    assert!(matches!(
        writer.map.scene(writer).unwrap().gesture,
        Gesture::Idle
    ));
    writer.map_input(
        Source::Grip("start".into()),
        Input::Move(Point::new(20_000., 20_000.)),
    );
    assert_eq!(
        writer.map.scene(writer).unwrap().node(NodeIndex::new(0)),
        &writer.map.scene(writer).unwrap().projection.graph.nodes[0]
    );
    assert!(fixture.jobs.try_recv().is_err());
}
#[test]
pub fn the_beats_beside_a_visible_card_mount_however_far_past_the_viewport_they_lie() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    let scene = writer.map_scene_mut().unwrap();
    // A small, close view of the first beat, so the next lies far past the overscan.
    let first = scene.node(NodeIndex::new(0)).clone();
    scene.selected = Some(scene.projection.graph.blocks[0].id.clone());
    scene.viewport = (100., 100.);
    scene.camera.zoom = 4.;
    scene.camera.x = -first.x * scene.camera.zoom;
    scene.camera.y = -first.y * scene.camera.zoom;
    let scene = &*scene;
    assert_eq!(
        scene.visible_indices().collect::<Vec<_>>(),
        [NodeIndex::new(0)]
    );
    assert_eq!(
        scene.mounted_indices().collect::<Vec<_>>(),
        [0, 1].map(NodeIndex::new)
    );
    // And the beat before one in view.
    let scene = writer.map_scene_mut().unwrap();
    let last = scene.node(NodeIndex::new(1)).clone();
    scene.selected = Some(scene.projection.graph.blocks[1].id.clone());
    scene.camera.x = -last.x * scene.camera.zoom;
    scene.camera.y = -last.y * scene.camera.zoom;
    let scene = &*scene;
    assert_eq!(
        scene.visible_indices().collect::<Vec<_>>(),
        [NodeIndex::new(1)]
    );
    assert_eq!(
        scene.mounted_indices().collect::<Vec<_>>(),
        [0, 1].map(NodeIndex::new)
    );
}
fn scene(writer: &Writer) -> &Scene {
    writer.map.scene(writer).unwrap()
}
#[test]
pub fn card_inputs_select_hover_open_search_and_drag_a_beat_into_a_saved_place() {
    let mut fixture = fixture().unwrap();
    let writer = &mut fixture.writer;
    let card = || Source::Card("later".into());

    writer.map_input(card(), Input::Hover(true));
    assert_eq!(scene(writer).hovered.as_deref(), Some("later"));
    writer.map_input(Source::Card("start".into()), Input::Hover(false));
    assert_eq!(
        scene(writer).hovered.as_deref(),
        Some("later"),
        "another card's leave"
    );
    writer.map_input(card(), Input::Hover(false));
    assert_eq!(scene(writer).hovered, None);

    writer.map_input(card(), Input::Focus);
    assert_eq!(scene(writer).selected.as_deref(), Some("later"));
    writer.map_input(Source::Viewport, Input::Search);
    assert!(matches!(
        writer.app_request,
        Some(crate::shell::Request::Search(crate::shell::Search::GoTo))
    ));

    let camera = scene(writer).camera;
    writer.map_input(Source::Viewport, Input::Pan(kurbo::Vec2::new(30., -20.)));
    assert_eq!(scene(writer).camera.x, camera.x + 30.);
    assert_eq!(scene(writer).camera.y, camera.y - 20.);
    writer.config.writer.zoom_to_pointer = false;
    writer.map_input(
        Source::Viewport,
        Input::Zoom {
            factor: 2.,
            anchor: Point::new(5., 5.),
        },
    );
    assert_eq!(scene(writer).camera.zoom, camera.zoom * 2.);

    // An unknown grip begins nothing; a known one drags its card and saves the place it ends at.
    writer.map_input(Source::Grip("absent".into()), Input::Begin(Point::ORIGIN));
    assert!(matches!(scene(writer).gesture, Gesture::Idle));
    let old = scene(writer).projection.graph.nodes[0].clone();
    let grip = || Source::Grip("start".into());
    writer.map_input(grip(), Input::Begin(Point::ORIGIN));
    writer.map_input(grip(), Input::Move(Point::new(100., 0.)));
    writer.map_input(grip(), Input::Finish);
    assert!(matches!(scene(writer).gesture, Gesture::Idle));
    support::finish_navigation(writer, &mut fixture.jobs).unwrap();
    let moved = scene(writer).projection.graph.nodes[0].x;
    assert_eq!(moved, old.x + 100. / scene(writer).camera.zoom);

    writer.map_input(
        Source::Grip("absent".into()),
        Input::Direction(kurbo::Vec2::new(1., 0.)),
    );
    assert!(
        fixture.jobs.try_recv().is_err(),
        "an unknown grip moves nothing"
    );

    writer.map_input(card(), Input::Open);
    assert_eq!(scene(writer).selected.as_deref(), Some("later"));

    // Arrow keys on a card focus its nearest neighbour; the host reports when focus arrives.
    writer.map_input(card(), Input::Direction(kurbo::Vec2::new(-1., -1.)));
    let token = scene(writer).focus.as_ref().unwrap().token.clone();
    writer.map_input(Source::Viewport, Input::Focused(input::FocusToken::new()));
    assert!(
        scene(writer).focus.is_some(),
        "another request's token leaves focus pending"
    );
    writer.map_input(Source::Viewport, Input::Focused(token));
    assert!(scene(writer).focus.is_none());

    // Inputs without a card change nothing a card owns.
    let selected = scene(writer).selected.clone();
    for input in [Input::Focus, Input::Rename, Input::Hover(true)] {
        writer.map_input(Source::Viewport, input);
    }
    assert_eq!(scene(writer).selected, selected);
    assert_eq!(scene(writer).hovered, None);

    // Without a visible map, map input is ignored.
    writer.map.workspace = Workspace::Script;
    writer.map_input(Source::Card("start".into()), Input::Focus);
    writer.map.workspace = Workspace::Map;
    assert_eq!(scene(writer).selected, selected);
}
