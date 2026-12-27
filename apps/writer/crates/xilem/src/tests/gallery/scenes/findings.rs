use super::*;
use std::process::Command;

const RELEASED: &str = ":: quay default\n> speaker=rhea @ffee6p8\n  The last ferry is already boarding.\n-> crossing\n\n:: crossing\n> speaker=rhea @rthh7ab\n  Bring the lamp; the pier lights are out again.\n> speaker=rhea @bqyvpqq\n  Mind the third step.\n-> landing\n\n:: landing\n> speaker=rhea @hk2m9wd\n  There. Dry land.\n-> END\n";
const FRENCH: &str = "msgid \"\"\nmsgstr \"Language: fr\\n\"\n\nmsgctxt \"ffee6p8\"\nmsgid \"The last ferry is already boarding.\"\nmsgstr \"Le dernier ferry embarque déjà.\"\n\nmsgctxt \"rthh7ab\"\nmsgid \"Bring the lamp; the pier lights are out again.\"\nmsgstr \"Prends la lampe ; les feux du quai sont encore éteints.\"\n\nmsgctxt \"bqyvpqq\"\nmsgid \"Mind the third step.\"\nmsgstr \"Attention à la troisième marche.\"\n\nmsgctxt \"hk2m9wd\"\nmsgid \"There. Dry land.\"\nmsgstr \"Voilà. La terre ferme.\"\n";
const REFUSED_LATER: &str = r#"{"schema_version":1,"types":{"watch":{"kind":"enum","values":["1st","2nd"]}},"speakers":{"rhea":{}}}"#;
const MANIFEST: &str = "format_version = 1\n[project]\ncontent_set = \"harbour\"\nversion = \"1\"\n\n[discovery]\ncatalogs = [\"*.po\"]\n\n[[scenes]]\nid = \"harbour\"\nasset = \"build/harbour.recitec\"\nblock = \"quay\"\nparticipants = [\"rhea\"]\n";

fn git(directory: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(["-c", "user.name=Recite"])
        .args(["-c", "user.email=recite@example.invalid"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?}");
}

fn released() -> tempfile::TempDir {
    // Project settings shows the folder, so its name has to be the same in every capture.
    let directory = tempfile::Builder::new()
        .prefix("recite-gallery-harbour")
        .rand_bytes(0)
        .tempdir()
        .expect("released project folder");
    let path = directory.path();
    let write = |name: &str, text: &str| fs::write(path.join(name), text).expect("project file");
    write("recite.project.toml", MANIFEST);
    write("harbour.recite", RELEASED);
    write("fr.po", FRENCH);
    git(path, &["init", "-q"]);
    git(path, &["add", "-A"]);
    git(path, &["commit", "-q", "-m", "v1"]);
    git(path, &["tag", "v1"]);
    write(
        "harbour.recite",
        &RELEASED
            .replace("> speaker=rhea @bqyvpqq\n  Mind the third step.\n", "")
            .replace("Dry land.", "Dry land at last."),
    );
    directory
}

pub(in crate::tests::gallery) fn findings(record: &mut Recorder, variant: Variant) {
    record.scene(
        &Meta {
            id: "script.findings",
            group: "Script",
            title: "Script, beats to check",
            intent: "Text its translations lack and a beat where players' saves lose their place: the register mark beside the beat, in the scene list and on the map, counted apart from problems.",
        },
        |record| {
            let directory = released();
            let named = MANIFEST.to_owned() + "\n[saves]\nbaseline = \"v1\"\n";
            fs::write(directory.path().join("recite.project.toml"), named).expect("manifest");
            let mut stage = stage(
                App::with_writer(open(directory.path(), "harbour.recite")),
                variant,
            );
            stage.shot(record, "Two beats to check");
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.edit_beat(2);
                }
            });
            stage.shot(record, "A beat to check, selected");
            command(&mut stage, WriterCommand::Map);
            stage.shot(record, "The same beats on the map");
        },
    );
    record.scene(
        &Meta {
            id: "script.project-warnings",
            group: "Script",
            title: "Script, a warning about the project",
            intent: "Names in the schema that the next version won't accept, listed with no beat marked, then beside two beats to check.",
        },
        |record| {
            for (step, beats) in [("Only the schema", false), ("With two beats to check", true)] {
                let directory = released();
                let root = directory.path();
                let mut manifest = MANIFEST.replace("[project]", "[project]\nschema = \"schema.json\"");
                if beats {
                    manifest.push_str("\n[saves]\nbaseline = \"v1\"\n");
                } else {
                    fs::write(root.join("harbour.recite"), RELEASED).expect("scene");
                }
                fs::write(root.join("recite.project.toml"), manifest).expect("manifest");
                fs::write(root.join("schema.json"), REFUSED_LATER).expect("schema");
                let mut stage = stage(App::with_writer(open(root, "harbour.recite")), variant);
                stage.act(|app| {
                    if let Some(writer) = app.writer.as_mut() {
                        writer.edit_beat(2);
                    }
                });
                stage.shot(record, step);
            }
        },
    );
    record.scene(
        &Meta {
            id: "project.release",
            group: "Project",
            title: "Project settings, naming a release",
            intent: "The offer to compare players' saves with a release, and the reviewed change before it is applied.",
        },
        |record| {
            let directory = released();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "harbour.recite")),
                variant,
            );
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.open_project_workspace(crate::workspaces::Open::Settings);
                }
            });
            stage.shot(record, "No release named");
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.workspaces.settings.release = "v1".into();
                    writer.compare_saves_with_release();
                }
            });
            stage.shot(record, "The change to review");
        },
    );
}
