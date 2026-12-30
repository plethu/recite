use super::*;
use recite_writer_app::shell::conversion::Step;
use std::path::PathBuf;
use xilem::masonry::{
    accesskit::Role,
    core::{
        TextEvent,
        keyboard::{Key, NamedKey},
    },
};

// Each capture owns its files. Only the rendered sheet sees a stable example folder.
fn page(app: &mut App) -> impl WidgetView<App, Widget = Passthrough> + use<> {
    let Some(flow) = app.conversion.as_mut() else {
        return gallery_page(app);
    };
    let source = flow.source.as_mut().map(example_path);
    let output = match &mut flow.step {
        Step::Complete { path, .. } => Some(example_path(path)),
        _ => None,
    };
    let page = gallery_page(app);
    let flow = app.conversion.as_mut().expect("mounted conversion");
    flow.source = source;
    if let (Step::Complete { path, .. }, Some(output)) = (&mut flow.step, output) {
        *path = output;
    }
    page
}

fn example_path(path: &mut PathBuf) -> PathBuf {
    let relative = path
        .strip_prefix(std::env::temp_dir())
        .expect("gallery fixture");
    let display = Path::new("/tmp/recite-gallery-conversion")
        .join(relative.iter().skip(1).collect::<PathBuf>());
    std::mem::replace(path, display)
}

pub(in crate::tests::gallery) fn conversions(record: &mut Recorder, variant: Variant) {
    record.scene(
        &Meta {
            id: "conversion.import",
            group: "Conversion",
            title: "Import, exact conversion",
            intent: "Choose a source, confirm the detected format, preview and confirm a new destination.",
        },
        |record| {
            let dir = tempfile::tempdir().expect("source folder");
            let source = dir.path().join("lamp.ink");
            fs::write(&source, "The lamp is lit.\n-> END\n").expect("Ink fixture");
            let mut stage = stage_with(App::empty(), variant, page);
            stage.focus("Import from another tool…");
            stage.activate("Import from another tool…");
            stage.shot(record, "Choose a source");
            stage.paste("Source file or folder", &source.display().to_string());
            stage.activate("Detect format");
            stage.shot(record, "Confirm the detected format");
            stage.activate("Preview conversion");
            stage.shot(record, "Exact preview");
            let destination = dir.path().join("new-project");
            stage.paste("New destination folder", &destination.display().to_string());
            stage.activate("Import to new folder");
            stage.shot(record, "Import completed");
            stage.activate("Open imported project");
            assert!(stage.state().writer.is_some());
        },
    );
    record.scene(
        &Meta {
            id: "conversion.partial",
            group: "Conversion",
            title: "Import, changes to review",
            intent: "Navigate findings, cancel, then review again and open the playable project.",
        },
        |record| {
            let dir = tempfile::tempdir().expect("source folder");
            let chapter = dir
                .path()
                .join("Harbour Lights/Dialogue and localisation/At the ferry");
            fs::create_dir_all(&chapter).expect("chapter folder");
            let source = chapter.join("conditions.ink");
            fs::write(
                &source,
                include_str!(
                    "../../../../../../../../crates/recite-import/tests/fixtures/ink/conditions.ink"
                ),
            )
            .expect("partial Ink fixture");
            let mut stage = stage_with(App::empty(), variant, page);
            let source_text = source.display().to_string();
            stage.focus("Import from another tool…");
            stage.activate("Import from another tool…");
            stage.paste("Source file or folder", &source_text);
            stage.activate("Detect format");
            stage.activate("Preview conversion");
            stage.shot(record, "Partial preview");
            stage.focus("Next finding");
            stage.shot(record, "Keyboard focus in the report");
            stage.activate("Next finding");
            stage.shot(record, "Next finding");
            stage.tab(false);
            if stage
                .harness_mut()
                .focused_widget()
                .is_some_and(|widget| widget.accessibility_role() == Role::ScrollBar)
            {
                let bar = stage.harness_mut().focused_widget().unwrap();
                assert!(bar.ctx().border_box().width() >= super::super::record::MINIMUM_TARGET);
                stage.shot(record, "Tab focuses the report scrollbar");
                stage
                    .harness_mut()
                    .process_text_event(TextEvent::key_down(Key::Named(NamedKey::End)));
                stage.settle();
                stage.shot(record, "End reveals the follow-up");
                stage.tab(false);
            }
            assert_eq!(
                stage
                    .harness_mut()
                    .focused_widget()
                    .unwrap()
                    .accessibility_role(),
                Role::TextInput
            );
            stage.shot(record, "Tab continues to destination controls");
            stage.activate("Cancel");
            stage.shot(record, "Cancel returns to Welcome");

            stage.activate("Import from another tool…");
            stage.paste("Source file or folder", &source_text);
            stage.activate("Detect format");
            stage.activate("Preview conversion");
            let destination = dir.path().join("new-project");
            stage.paste("New destination folder", &destination.display().to_string());
            stage.activate("Import with reported changes");
            stage.shot(record, "Playable project imported with changes");
            stage.activate("Open imported project");
            assert!(stage.state().writer.is_some());
        },
    );
    record.scene(
        &Meta {
            id: "conversion.repair",
            group: "Conversion",
            title: "Import, sources need repair",
            intent: "Review the undeclared speaker, then save recoverable sources.",
        },
        |record| {
            let dir = tempfile::tempdir().expect("source folder");
            let source = dir.path().join("harbour.json");
            fs::write(
                &source,
                include_str!("../../../../../../../../fixtures/import/undeclared-speaker.json"),
            )
            .expect("Recite JSON fixture");
            let mut stage = stage_with(App::empty(), variant, page);
            stage.activate("Import from another tool…");
            stage.paste("Source file or folder", &source.display().to_string());
            stage.activate("Detect format");
            stage.activate("Preview conversion");
            stage.shot(record, "Repair preview");
            let destination = dir.path().join("recovered-harbour");
            stage.paste("New destination folder", &destination.display().to_string());
            stage.shot(record, "Confirm sources for repair");
            stage.activate("Save sources for repair");
            stage.shot(record, "Sources saved for repair");
            assert!(destination.join("src/dock.recite").is_file());
            assert!(!destination.join("build").exists());
        },
    );
    record.scene(
        &Meta {
            id: "conversion.invalid",
            group: "Conversion",
            title: "Import, malformed source",
            intent: "Explain why conversion stopped and keep the finding available for retry.",
        },
        |record| {
            let dir = tempfile::tempdir().expect("source folder");
            let source = dir.path().join("broken.yarn");
            fs::write(&source, "title: Dock\n---\nHello\n").expect("malformed Yarn fixture");
            let mut stage = stage_with(App::empty(), variant, page);
            stage.activate("Import from another tool…");
            stage.paste("Source file or folder", &source.display().to_string());
            stage.activate("Detect format");
            stage.activate("Preview conversion");
            stage.shot(record, "Malformed source");
        },
    );
    record.scene(
        &Meta {
            id: "conversion.export",
            group: "Conversion",
            title: "Export a translated project",
            intent: "Open the project menu, choose a format and review the preview while the manuscript stays open.",
        },
        |record| {
            let dir = sample();
            let writer = open(dir.path(), "harbour.recite");
            let mut stage = stage_with(App::with_writer(writer), variant, page);
            stage.activate("Workspace");
            stage.shot(record, "Export in the project menu");
            stage.focus("Export project…");
            stage.activate("Export project…");
            stage.shot(record, "Select a target format");
            stage.activate("JSON");
            stage.shot(record, "JSON export preview");
            stage.activate("Cancel");
            stage.shot(record, "Cancel returns to the project menu");
        },
    );
}
