use super::*;
use crate::navigation::Target;
use crate::{
    keyed::keyed,
    tests::support::mounted::{Drive, Logic, Query, ViewHarness, mount, selected, starting_with},
};
use recite_writer_session::location::{Location, Screen as LinkedScreen};
use std::fmt::Write as _;
use xilem::{WidgetView, masonry::widgets::Passthrough};

fn surface(writer: &mut Writer) -> impl WidgetView<Writer, Widget = Passthrough> + use<> {
    keyed((), crate::view::writer(writer))
}

#[test]
fn mounted_source_context_pages_and_source_links_keep_the_translation_draft() {
    let texts = [
        "Earlier source context. ".repeat(80),
        "Selected source prose. ".repeat(80),
        "Later source context. ".repeat(80),
    ];
    let mut source = ":: start default\n".to_owned();
    let mut po = String::new();
    for (index, text) in texts.iter().enumerate() {
        let _ = write!(source, "> @line_{index}\n  {text}\n");
        let _ = write!(
            po,
            "#. file: scene.recite\n#. block: start\nmsgctxt \"line_{index}\"\nmsgid \"{text}\"\nmsgstr \"Original translation {index}.\"\n\n"
        );
    }
    source.push_str("-> END\n");
    let directory = support::project(&source).unwrap();
    fs::write(directory.path().join("fr.po"), &po).unwrap();
    let mut writer = support::open(&directory).unwrap();
    let mut driver = ToolDriver::new(&mut writer);
    writer.open_localisation();
    writer.localisation.path = directory.path().join("fr.po").display().to_string();
    writer.open_catalogue_path();
    driver.finish(&mut writer);
    let id = writer.localisation.slot.document().unwrap().entries()[1].id();
    let key = EntryKey {
        catalogue: writer.localisation.slot.identity().unwrap().clone(),
        id,
    };
    writer.inspect_translation(&key);
    driver.finish(&mut writer);
    let mut mounted = mount(writer, surface);
    let mut driver = ToolDriver::new(mounted.state_mut());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut navigation) = mpsc::unbounded_channel();
    mounted.state_mut().navigation.sender = Some(sender);
    mounted.state_mut().navigation.runtime = Some(runtime.handle().clone());
    mounted.replace_text("Translation", "Retained translation while reading source.");
    mounted.activate("More translation source");
    mounted.activate("Previous translation source part");
    mounted.activate("More source context");
    mounted.activate("Previous source context");
    mounted.activate("Show source passage");
    support::finish_navigation(mounted.state_mut(), &mut navigation).unwrap();
    mounted.settle();
    assert_eq!(
        mounted.state().session.model().view(),
        &View::Passage("line_1".into())
    );
    assert_eq!(
        form(mounted.state(), &key),
        "Retained translation while reading source."
    );
    mounted.activate("Back");
    support::finish_navigation(mounted.state_mut(), &mut navigation).unwrap();
    driver.finish(mounted.state_mut());
    mounted.settle();
    let linked = Location {
        screen: LinkedScreen::Localise,
        document: "scene.recite".into(),
        catalogue: Some("fr.po".into()),
        passage: Some("line_1".into()),
        ..Location::default()
    };
    mounted
        .state_mut()
        .navigate(Target::Location(linked.clone()));
    support::finish_navigation(mounted.state_mut(), &mut navigation).unwrap();
    mounted.settle();
    mounted.activate("More source passage · line_1");
    mounted.activate("Previous source part · line_1");
    mounted.activate("Translation details · line_1");
    mounted.activate("Open translation entry");
    driver.finish(mounted.state_mut());
    mounted.settle();
    assert_eq!(
        form(mounted.state(), &key),
        "Retained translation while reading source."
    );
    mounted.state_mut().navigate(Target::Location(linked));
    support::finish_navigation(mounted.state_mut(), &mut navigation).unwrap();
    mounted.settle();
    mounted.activate("Open translation queue");
    driver.finish(mounted.state_mut());
    mounted.settle();
    // The queue filters as the text is typed.
    mounted.type_text("Search translations", "Selected source");
    driver.finish(mounted.state_mut());
    mounted.settle();
    mounted.activate(starting_with("Open translation · "));
    driver.finish(mounted.state_mut());
    mounted.settle();
    mounted.activate("Preview this passage");
    support::finish_navigation(mounted.state_mut(), &mut navigation).unwrap();
    assert!(mounted.state().trial.visible);
    assert_eq!(
        form(mounted.state(), &key),
        "Retained translation while reading source."
    );
    assert_eq!(
        fs::read_to_string(directory.path().join("fr.po")).unwrap(),
        po
    );
    assert_eq!(
        fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
        source
    );
}

#[test]
fn mounted_unsaved_translation_reentry_and_paged_report_keep_close_recoverable() {
    let (directory, writer, _) = fixture();
    let key = key(&writer);
    let mut mounted = mount(writer, surface);
    let mut driver = ToolDriver::new(mounted.state_mut());
    mounted.replace_text("Translation", "Discard only this translation.");
    mounted.state_mut().change(|model| {
        model.set_draft("Retain source recovery.".into());
        Ok(())
    });
    // Close lives in the Workspace menu on every screen.
    mounted.activate("Workspace");
    mounted.activate("Close");
    assert_eq!(mounted.state().phase(), Phase::ConfirmClose);
    mounted.activate("Open unsaved translations");
    driver.finish(mounted.state_mut());
    mounted.settle();
    assert_eq!(mounted.state().phase(), Phase::Writing);
    assert_eq!(
        form(mounted.state(), &key),
        "Discard only this translation."
    );
    let report = format!(
        "Report start\n{}\nReport end",
        "A detailed diagnostic remains readable without losing the translation. ".repeat(60)
    );
    mounted.state_mut().catalogue_feedback(&report);
    mounted.settle();
    assert!(mounted.shows_text("Report start"));
    let parts = mounted.state().localisation.report.len();
    assert!(parts > 1);
    for _ in 1..parts {
        mounted.activate("More catalogue report");
    }
    assert!(mounted.shows_text("Report end"));
    mounted.activate("Previous catalogue report part");
    assert!(!mounted.shows_text("Report end"));
    // Close lives in the Workspace menu on every screen.
    mounted.activate("Workspace");
    mounted.activate("Close");
    mounted.activate("Discard translations and close");
    driver.finish(mounted.state_mut());
    assert_eq!(mounted.state().phase(), Phase::Closed);
    assert_eq!(
        fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
        SOURCE
    );
    drop(mounted);
    assert!(
        !Catalogue::open_recoverable(&directory.path().join("fr.po"))
            .unwrap()
            .dirty()
    );
    let reopened = support::open(&directory).unwrap();
    assert_eq!(reopened.session.model().draft(), "Retain source recovery.");
}
