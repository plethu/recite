//! A translation entry with plural forms, each named for the counts it covers.
use super::*;
use crate::workspaces::tests::ToolDriver;

// One plural line with a Russian catalogue, whose rule shows each form's exceptions.
const CRATES: &str = ":: harbour default\n> bind=(count:int=$crates) @ffee6p8\n  One crate is still on the pier.\n  | The crates are still on the pier.\n-> END\n";
const RUSSIAN: &str = "msgid \"\"\nmsgstr \"Language: ru\\nPlural-Forms: nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);\\n\"\n\n#. file: harbour.recite\n#. block: harbour\nmsgctxt \"ffee6p8\"\nmsgid \"One crate is still on the pier.\"\nmsgid_plural \"The crates are still on the pier.\"\nmsgstr[0] \"На причале ещё остался ящик.\"\nmsgstr[1] \"На причале ещё остались ящики.\"\nmsgstr[2] \"\"\n";

/// A project whose one scene has a plural line, translated into Russian.
fn project() -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("plural project folder");
    let path = directory.path();
    for (name, contents) in [
        ("recite.project.toml", "format_version = 1\n"),
        ("harbour.recite", CRATES),
        ("ru.po", RUSSIAN),
    ] {
        fs::write(path.join(name), contents).expect("plural project file");
    }
    directory
}

pub(super) fn plural(record: &mut Recorder, variant: Variant) {
    record.scene(
        &Meta {
            id: "localise.plural",
            group: "Workspaces",
            title: "Translation, a plural entry",
            intent: "A Russian plural entry: each form is named for its CLDR category, with the counts it covers and their exceptions.",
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
                writer.localisation.path = directory.path().join("ru.po").display().to_string();
                writer.open_catalogue_path();
                tools.finish(writer);
                let catalogue = writer.localisation.slot.identity().expect("ru.po").clone();
                let id = writer.localisation.slot.document().expect("ru.po").entries()[1].id();
                writer.inspect_translation(&recite_writer_app::localisation::EntryKey {
                    catalogue,
                    id,
                });
                tools.finish(writer);
            });
            stage.shot(record, "Plural entry");
        },
    );
}
