//! A translation entry whose neighbouring lines in its beat are quoted as nearby source.
use super::*;
use crate::workspaces::tests::ToolDriver;

// Three spoken lines in one beat, so the middle one has a line either side.
// The catalogue names each line's speaker, as extraction does.
const PIER: &str = ":: harbour default\n> @pier001\n  The ferry's late again.\n> @pier002\n  Fog off the breakwater. Nobody's sailing until it lifts.\n> @pier003\n  Then we wait with the crates.\n-> END\n";
const FRENCH: &str = "msgid \"\"\nmsgstr \"Language: fr\\n\"\n\n#. file: harbour.recite\n#. block: harbour\n#. speaker: mara\nmsgctxt \"pier001\"\nmsgid \"The ferry's late again.\"\nmsgstr \"Le ferry est encore en retard.\"\n\n#. file: harbour.recite\n#. block: harbour\n#. speaker: ivo\nmsgctxt \"pier002\"\nmsgid \"Fog off the breakwater. Nobody's sailing until it lifts.\"\nmsgstr \"\"\n\n#. file: harbour.recite\n#. block: harbour\n#. speaker: mara\nmsgctxt \"pier003\"\nmsgid \"Then we wait with the crates.\"\nmsgstr \"\"\n";

fn project() -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("nearby project folder");
    let path = directory.path();
    for (name, contents) in [
        ("recite.project.toml", "format_version = 1\n"),
        ("harbour.recite", PIER),
        ("fr.po", FRENCH),
    ] {
        fs::write(path.join(name), contents).expect("nearby project file");
    }
    directory
}

pub(super) fn nearby(record: &mut Recorder, variant: Variant) {
    record.scene(
        &Meta {
            id: "localise.nearby",
            group: "Workspaces",
            title: "Translation, with nearby source",
            intent: "An entry in the middle of its beat: the lines either side are quoted under a muted label, selectable like any paragraph.",
        },
        |record| {
            let directory = project();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "harbour.recite")),
                variant,
            );
            stage.act(|app| {
                let Some(writer) = &mut app.writer else {
                    return;
                };
                let mut tools = ToolDriver::new(writer);
                writer.open_localisation();
                writer.localisation.path = directory.path().join("fr.po").display().to_string();
                writer.open_catalogue_path();
                tools.finish(writer);
                let catalogue = writer.localisation.slot.identity().expect("fr.po").clone();
                let id = writer.localisation.slot.document().expect("fr.po").entries()[2].id();
                writer.inspect_translation(&recite_writer_app::localisation::EntryKey {
                    catalogue,
                    id,
                });
                tools.finish(writer);
            });
            stage.shot(record, "Entry with nearby source");
        },
    );
}
