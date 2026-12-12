use super::*;
use crate::{
    keyed::keyed,
    tests::support::mounted::{Drive, Logic, Query, ViewHarness, mount, selected, starting_with},
};
use xilem::{WidgetView, masonry::widgets::Passthrough};

fn surface(writer: &mut Writer) -> impl WidgetView<Writer, Widget = Passthrough> + use<> {
    keyed((), crate::view::writer(writer))
}

#[test]
fn mounted_catalogue_notice_compares_without_applying_drafts_and_retires_with_its_lifetime() {
    let directory = support::project(SOURCE).unwrap();
    let po = directory.path().join("fr.po");
    let original = "msgctxt \"ffee6p8\"\nmsgid \"Hello.\"\nmsgstr \"Bonjour.\"\n";
    fs::write(&po, original).unwrap();
    let writer = support::open(&directory).unwrap();
    let mut mounted = mount(writer, surface);
    let mut tools = ToolDriver::new(mounted.state_mut());
    mounted.state_mut().open_localisation();
    mounted.settle();
    mounted.activate("Open a catalogue…");
    mounted.type_text("Catalogue path", po.to_str().unwrap());
    mounted.activate("Open catalogue");
    tools.finish(mounted.state_mut());
    mounted.settle();
    mounted.activate(starting_with("Open translation · "));
    tools.finish(mounted.state_mut());
    mounted.settle();
    mounted.replace_text("Translation", "Pending translation.");
    let key = mounted
        .state()
        .localisation
        .preview_catalogue()
        .unwrap()
        .changed_entries()
        .next()
        .unwrap();
    mounted.state_mut().change(|model| {
        model.set_draft("Pending manuscript.".into());
        Ok(())
    });
    let mut observations = connect(mounted.state_mut());
    let source = directory.path().join("scene.recite");
    fs::write(&source, SOURCE.replace("Hello.", "External source.")).unwrap();
    let external = original.replace("Bonjour.", "External translation.");
    fs::write(&po, &external).unwrap();
    changed(mounted.state_mut(), [source.clone(), po.clone()]);
    finish(mounted.state_mut(), &mut observations);
    assert_eq!(mounted.state().notices.found.len(), 2);
    mounted.settle();
    mounted.activate("Next changed file");
    assert!(matches!(
        mounted.state().notices.selected(),
        Some((Target::Catalogue(_), _))
    ));
    mounted.activate("Compare changed file");
    tools.finish(mounted.state_mut());
    mounted.settle();
    mounted.id("Keep translation drafts");
    assert_eq!(
        mounted
            .state()
            .localisation
            .preview_catalogue()
            .unwrap()
            .draft(key)
            .unwrap()
            .forms[0],
        "Pending translation."
    );
    assert_eq!(
        mounted.state().session.model().draft(),
        "Pending manuscript."
    );
    assert_eq!(mounted.state().session.model().document().source(), SOURCE);
    assert_eq!(fs::read_to_string(&po).unwrap(), external);
    mounted.activate("Keep translation drafts");
    tools.finish(mounted.state_mut());
    mounted.settle();
    assert_eq!(
        fs::read_to_string(&po).unwrap(),
        external,
        "comparison resolution does not save"
    );
    mounted.activate("Dismiss notice");
    assert_eq!(mounted.state().notices.found.len(), 1);
    // A save/reopen changes catalogue authority even at the same path.
    changed(mounted.state_mut(), [po.clone()]);
    let old = observations.try_recv().unwrap().observe();
    mounted.state_mut().save_translation_drafts();
    tools.finish(mounted.state_mut());
    mounted.settle();
    mounted.activate("Catalogue files");
    mounted.activate("Reload catalogue");
    tools.finish(mounted.state_mut());
    let window = mounted.state().window;
    mounted.state_mut().accept_external_notice(Output {
        window,
        event: Event::Observed(old),
    });
    mounted.state_mut().resume_external_notices();
    assert!(
        !mounted
            .state()
            .notices
            .found
            .keys()
            .any(|target| matches!(target, Target::Catalogue(_)))
    );
    mounted.settle();
    mounted.activate("Dismiss notice");
    assert!(mounted.state().notices.found.is_empty());
    assert_eq!(
        mounted.state().session.model().draft(),
        "Pending manuscript."
    );
    assert!(
        fs::read_to_string(&source)
            .unwrap()
            .contains("External source.")
    );
}
