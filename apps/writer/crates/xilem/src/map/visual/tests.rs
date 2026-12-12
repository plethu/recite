use super::*;
use crate::presentation::ShapedText;
use crate::tests::support::writer::mount_writer_with;
use crate::tests::support::{
    mounted::{Drive, Logic, Query, ViewHarness, mount, selected, starting_with},
    native_label,
};
use xilem::masonry::accesskit::{Role, Toggled};
use xilem::masonry::core;
use xilem::masonry::testing::TestHarnessParams;
use xilem::masonry::widgets;
use xilem::{ViewCtx, core::View, masonry::testing::TestHarness};

fn manuscript(harness: &TestHarness<widgets::Passthrough>) -> Option<core::WidgetId> {
    let mut pending = vec![harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if let Some(input) = widget.downcast::<widgets::TextInput>() {
            return Some(input.area_pod().id());
        }
        pending.extend(widget.children());
    }
    None
}

#[test]
fn compact_split_keeps_the_manuscript_visible_and_retains_the_requested_workspace() {
    let fixture = fixture().unwrap();
    let mut writer = fixture.writer;
    writer.viewport.width = 1280.;
    writer.map.workspace = Workspace::Split;
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(recite_config::WriterPresentationField::UiScale, 200)
        .unwrap();
    writer.configure(config);
    let mut mounted = mount(writer, support::writer::page);
    assert!(manuscript(mounted.harness()).is_some());
    assert!(!mounted.shows_text("Scene map"));
    // No in-sheet hint: the status line explains, and Script shows as the honoured mode.
    assert!(!mounted.shows_text("Script shown · widen the window for Split"));
    // The Split segment keeps its name and is disabled; the status line says why.
    assert!(mounted.shows_text("Split needs a wider window"));
    assert!(mounted.widget("Split").ctx().is_disabled());
    let tree = mounted.harness().access_tree();
    let mut pending = vec![tree.state().root()];
    let mut checked = Vec::new();
    while let Some(node) = pending.pop() {
        if node.role() == Role::RadioButton && node.toggled() == Some(Toggled::True) {
            checked.extend(node.label());
        }
        pending.extend(node.children());
    }
    assert!(checked.iter().any(|label| label == "Script"), "{checked:?}");
    assert!(!checked.iter().any(|label| label == "Split"), "{checked:?}");
    assert_eq!(mounted.state().map.workspace, Workspace::Split);
}

#[test]
fn scene_map_renders_at_personal_scales_and_split_workspace() {
    for scale in [100, 200] {
        for workspace in [Workspace::Map, Workspace::Split] {
            let fixture = fixture().unwrap();
            let mut writer = fixture.writer;
            let width = if scale == 200 && workspace == Workspace::Split {
                2400
            } else {
                1440
            };
            writer.viewport.width = f64::from(width);
            writer.map.workspace = workspace;
            let mut config = writer.config.clone();
            config.writer.presentation = config
                .writer
                .presentation
                .with_value(recite_config::WriterPresentationField::UiScale, scale)
                .unwrap();
            writer.configure(config);
            let mut mounted =
                mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((width, 1000)));
            mounted.settle();
            let tree = mounted.harness().access_tree();
            let mut pending = vec![tree.state().root()];
            let mut labels = vec![];
            while let Some(node) = pending.pop() {
                if let Some(label) = node.label() {
                    labels.push(label);
                }
                pending.extend(node.children());
            }
            assert!(labels.iter().any(|label| label == "Scene map"));
            if workspace == Workspace::Split {
                assert!(
                    manuscript(mounted.harness()).is_some(),
                    "Split retains writing alongside Map at both interface scales"
                );
                assert_eq!(mounted.state().map.workspace, Workspace::Split);
            }
            assert!(
                labels.iter().any(|label| label.contains("start")),
                "{labels:?}"
            );
            for dpi in [1., 1.25, 1.] {
                mounted
                    .harness_mut()
                    .process_window_event(core::WindowEvent::Rescale(dpi));
                mounted.settle();
                let scene = mounted.state().map.scene(mounted.state()).unwrap();
                let card = mounted
                    .harness()
                    .get_widget_with_id(native::named(mounted.harness(), "start"));
                let bounds = card
                    .ctx()
                    .window_transform()
                    .transform_rect_bbox(card.ctx().border_box());
                assert!(
                    (bounds.width() - f64::from(scene.node(0).width * scene.camera.zoom)).abs()
                        < 0.01,
                    "{scale}% UI, {dpi} DPI: camera zoom must be the sole world-to-logical scale: {bounds:?}"
                );
            }
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_MAP") {
                mounted
                    .harness_mut()
                    .render()
                    .save(format!("{prefix}-{workspace:?}-{scale}.png"))
                    .unwrap();
                if workspace == Workspace::Split {
                    let field =
                        manuscript(mounted.harness()).expect("Split retains its manuscript");
                    let target = mounted.harness_mut().make_dyn_tag_for_widget(field);
                    mounted.harness_mut().scroll_into_view(target);
                    mounted
                        .harness_mut()
                        .render()
                        .save(format!("{prefix}-{workspace:?}-manuscript-{scale}.png"))
                        .unwrap();
                }
            }
        }
    }
}

#[test]
fn a_card_cuts_a_speaker_name_too_long_for_it_and_its_name_keeps_it_whole() {
    const NAME: &str = "Harbourmaster Ilse Marrow of the Lower Quay, Keeper of the Breakwater Lights and Warden of the Tide Bell";
    for scale in [100, 200] {
        let directory = tempfile::tempdir().unwrap();
        for (file, contents) in [
            (
                "recite.project.toml",
                "format_version = 1\n[project]\ncontent_set = \"test\"\nversion = \"1\"\nschema = \"schema.json\"\n",
            ),
            (
                "schema.json",
                &format!(
                    r#"{{"schema_version":1,"speakers":{{"ilse":{{"display_name":"{NAME}"}}}}}}"#
                ),
            ),
            (
                "scene.recite",
                ":: start default\n> speaker=ilse @first\n  The tide's turned.\n-> END\n",
            ),
        ] {
            std::fs::write(directory.path().join(file), contents).unwrap();
        }
        // The fixture keeps its runtime alive for the navigation the map's beat follows.
        let fixture = fixture_project(directory).unwrap();
        let mut writer = fixture.writer;
        writer.viewport.width = 1440.;
        let mut config = writer.config.clone();
        config.writer.presentation = config
            .writer
            .presentation
            .with_value(recite_config::WriterPresentationField::UiScale, scale)
            .unwrap();
        writer.configure(config);
        let mut mounted =
            mount_writer_with(writer, TestHarnessParams::DEFAULT.with_size((1440, 1000)));
        mounted.settle();
        let card = mounted
            .harness()
            .get_widget_with_id(native::named(mounted.harness(), "start"));
        let bounds = |widget: &core::WidgetRef<'_, dyn core::Widget>| {
            widget
                .ctx()
                .window_transform()
                .transform_rect_bbox(widget.ctx().border_box())
        };
        let card_bounds = bounds(&card);
        // The card's name, which assistive technology reads, holds the whole name.
        assert!(
            native_label(mounted.harness(), card.id()).is_some_and(|label| label.contains(NAME)),
            "{scale}%"
        );
        let mut voices = Vec::new();
        let mut pending = vec![card];
        while let Some(widget) = pending.pop() {
            if let Some(text) = widget.downcast::<ShapedText>()
                && text.inner().displayed_text().starts_with("Harbourmaster")
            {
                voices.push((text.inner().displayed_text().to_owned(), bounds(&widget)));
            }
            pending.extend(widget.children());
        }
        let [(shown, voice)] = voices.as_slice() else {
            panic!("{scale}%: {voices:?}");
        };
        // The voice line ends in an ellipsis inside the card rather than running past it.
        assert!(
            shown.ends_with('…') && shown.len() < NAME.len(),
            "{scale}%: {shown}"
        );
        assert!(
            card_bounds.x0 <= voice.x0 && voice.x1 <= card_bounds.x1,
            "{scale}%: {voice:?} leaves {card_bounds:?}"
        );
    }
}
