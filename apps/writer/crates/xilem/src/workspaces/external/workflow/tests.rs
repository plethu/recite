use super::*;
use crate::{
    Writer,
    external_editor::tests::Driver as EditorDriver,
    keyed::keyed,
    tests::support::mounted::{Drive, Logic, Query, ViewHarness, mount, selected, starting_with},
    workspaces::tests::ToolDriver,
};
use xilem::{WidgetView, masonry::widgets::Passthrough};

fn surface(writer: &mut Writer) -> impl WidgetView<Writer, Widget = Passthrough> + use<> {
    keyed((), crate::view::writer(writer))
}

#[test]
fn mounted_merge_pages_preserve_drafts_through_rejected_import_and_save_the_reviewed_repair() {
    let directory = support::project(SOURCE).unwrap();
    let mut writer = support::open(&directory).unwrap();
    let draft = format!(
        "Pending start {} Pending end",
        "retained author prose ".repeat(100)
    );
    writer.change(|model| {
        model.set_draft(draft.clone());
        Ok(())
    });
    let path = directory.path().join("scene.recite");
    let external = SOURCE.replace("Original manuscript.", "External manuscript.");
    fs::write(&path, &external).unwrap();
    let mut mounted = mount(writer, surface);
    let mut tools = ToolDriver::new(mounted.state_mut());
    let mut editor = EditorDriver::new(mounted.state_mut());
    mounted.state_mut().compare_disk_changes();
    tools.finish(mounted.state_mut());
    mounted.settle();
    // The whole field draft shows at once; nothing pages.
    assert!(mounted.shows_text("Pending start"));
    assert!(mounted.shows_text("Pending end"));
    mounted.activate("Export merge draft");
    tools.finish(mounted.state_mut());
    mounted.settle();
    let artifact = mounted
        .state()
        .workspaces
        .external
        .inspection()
        .unwrap()
        .artifact
        .as_ref()
        .unwrap()
        .source
        .clone();
    assert!(fs::read_to_string(&artifact).unwrap().contains(&draft));
    mounted.activate("Open merge draft in editor");
    editor.complete(mounted.state_mut(), &artifact, Ok(()));
    assert!(mounted.state().status.contains("Import reviewed merge"));
    fs::write(
        &artifact,
        format!(
            ":: start default\n-> missing_{}\n",
            "long_target_".repeat(200)
        ),
    )
    .unwrap();
    mounted.activate("Import reviewed merge");
    tools.finish(mounted.state_mut());
    mounted.settle();
    assert_eq!(mounted.state().session.model().draft(), draft);
    assert_eq!(mounted.state().session.model().document().source(), SOURCE);
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
    assert!(
        mounted.state().workspaces.external.report.len() > 1,
        "complete validation details must remain available: {}",
        mounted.state().status
    );
    let merged = SOURCE.replace("Original manuscript.", "Reviewed merged manuscript.");
    fs::write(&artifact, &merged).unwrap();
    mounted.activate("Import reviewed merge");
    tools.finish(mounted.state_mut());
    mounted.settle();
    assert_eq!(mounted.state().session.model().document().source(), merged);
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
    assert!(mounted.state().recovery_copy.as_ref().unwrap().is_file());
    assert!(mounted.shows_text("Reviewed merge adopted"));
    assert!(!mounted.shows_text("Keep mine"));
    assert!(!mounted.shows_text("Import reviewed merge"));
    mounted.activate("Return to writing");
    let (sender, mut saves) = mpsc::unbounded_channel();
    mounted.state_mut().work.sender = Some(sender);
    mounted.activate("Save");
    support::finish_work(mounted.state_mut(), &mut saves).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), merged);
}

#[test]
fn completed_disk_decisions_replace_unresolved_choices_at_both_scales() {
    for scale in [100, 200] {
        for (keep, heading) in [
            (true, "Writer version kept"),
            (false, "Inspected disk version loaded"),
        ] {
            let directory = support::project(SOURCE).unwrap();
            let mut writer = support::open(&directory).unwrap();
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(recite_config::WriterPresentationField::UiScale, scale)
                .unwrap();
            let path = directory.path().join("scene.recite");
            let disk = SOURCE.replace("Original manuscript.", "External manuscript.");
            fs::write(&path, &disk).unwrap();
            let mut mounted = mount(writer, surface);
            let mut tools = ToolDriver::new(mounted.state_mut());
            mounted.state_mut().compare_disk_changes();
            tools.finish(mounted.state_mut());
            mounted.settle();
            if keep {
                mounted.state_mut().keep_writer_version();
            } else {
                mounted.state_mut().use_inspected_disk();
            }
            tools.finish(mounted.state_mut());
            mounted.settle();
            assert!(mounted.shows_text(heading));
            assert!(mounted.shows_text("Return to writing"));
            assert!(mounted.shows_text("Show recovery copy location"));
            for retired in [
                "Compare disk changes",
                "Keep mine",
                "Use disk version",
                "Export merge draft",
            ] {
                assert!(!mounted.shows_text(retired), "{retired}");
            }
            assert_eq!(fs::read_to_string(path).unwrap(), disk);
            mounted.activate("Inspect current disk version");
            tools.finish(mounted.state_mut());
            mounted.settle();
            assert!(mounted.shows_text("Compare disk changes"));
            assert!(!mounted.shows_text(heading));
        }
    }
}
