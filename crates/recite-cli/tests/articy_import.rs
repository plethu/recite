#![cfg(test)]

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support::*;

fn folder(files: &[(&str, &str)]) -> TempDir {
    let folder = TempDir::new().expect("tempdir");
    for (path, contents) in files {
        write_file(folder.path(), path, contents);
    }
    folder
}

fn refusal(folder: &Path, args: &[&str]) -> String {
    let import = run(recite().current_dir(folder).arg("import").args(args));
    import.assert_failure();
    stderr(&import)
}

#[test]
fn articy_manifest_is_an_explicit_import_family() {
    let temp = folder(&[("manifest.json", "{}")]);
    let refused = refusal(temp.path(), &["--from", "articy", "manifest.json"]);
    assert!(refused.contains("manifest/package"), "{refused}");
    let generic = refusal(temp.path(), &["manifest.json"]);
    assert!(
        generic.contains("neither a list of records nor a project"),
        "{generic}"
    );
}

fn articy_fixture() -> TempDir {
    folder(&[
        (
            "manifest.json",
            include_str!("../../../fixtures/import/articy/manifest.json"),
        ),
        (
            "objects.json",
            include_str!("../../../fixtures/import/articy/objects.json"),
        ),
        (
            "texts.json",
            include_str!("../../../fixtures/import/articy/texts.json"),
        ),
        (
            "types.json",
            include_str!("../../../fixtures/import/articy/types.json"),
        ),
    ])
}

#[test]
fn articy_import_writes_a_playable_localised_project() {
    let temp = articy_fixture();
    let preview = run(recite().current_dir(temp.path()).args([
        "import",
        "--from",
        "articy",
        "manifest.json",
    ]));
    preview.assert_success();
    assert!(!temp.path().join("out").exists());
    let import = run(recite().current_dir(temp.path()).args([
        "import",
        "--from",
        "articy",
        "manifest.json",
        "--output",
        "out",
    ]));
    import.assert_success();
    let project = temp.path().join("out");
    let sources = fs::read_to_string(project.join("src/manifest.recite")).expect("source");
    assert!(sources.contains("speaker=Mina"), "{sources}");
    let names = fs::read_to_string(project.join("original-names.toml")).expect("original names");
    assert!(names.contains("0x0100000100000002"), "{names}");
    let french = fs::read_to_string(project.join("locales/fr.po")).expect("French catalogue");
    assert!(french.contains("Sonne la cloche de brume."), "{french}");
    let play = run(recite()
        .current_dir(&project)
        .args(["play", "--ui", "plain"]));
    play.assert_success();
    let transcript = stdout(&play);
    assert!(transcript.contains("Ring the fog bell."), "{transcript}");
    assert!(
        transcript.contains("The harbour can hear us."),
        "{transcript}"
    );
    assert!(transcript.find("Ring the fog bell.") < transcript.find("The harbour can hear us."));
    let french_play = run(recite().current_dir(&project).args([
        "play",
        "--ui",
        "plain",
        "--locale",
        "fr",
        "--catalog",
        "fr=locales/fr.po",
    ]));
    french_play.assert_success();
    french_play.assert_stdout_contains("Sonne la cloche de brume.");
}

#[test]
fn articy_gate_losses_require_acceptance_and_stop_play_at_the_gate() {
    let temp = articy_fixture();
    let path = temp.path().join("objects.json");
    let source = fs::read_to_string(&path).expect("source");
    let mut objects: serde_json::Value = serde_json::from_str(&source).expect("objects");
    let pin = &mut objects["Objects"][3]["Properties"]["OutputPins"][0];
    assert_eq!(pin["Id"], "first_out");
    pin["Text"] = "has_clearance = true".into();
    fs::write(path, objects.to_string()).expect("add a pin script");
    let structured = run(recite().current_dir(temp.path()).args([
        "import",
        "--format",
        "structured",
        "--from",
        "articy",
        "manifest.json",
    ]));
    structured.assert_success();
    let events = records(&structured);
    let report = &events.last().expect("final event")["data"]["report"];
    assert_eq!(report["family"], "articy");
    assert_eq!(report["status"], "partial");
    assert_eq!(report["items"][0]["provenance"]["file"], "objects.json");
    assert_eq!(
        report["items"][0]["provenance"]["location"]["pointer"],
        "/Objects/3/Properties/OutputPins/0/Text",
    );

    let args = ["--from", "articy", "manifest.json", "--output", "out"];
    let refused = refusal(temp.path(), &args);
    assert!(
        refused.contains("output pin blocks continuation"),
        "{refused}"
    );
    assert!(!temp.path().join("out").exists());
    run(recite()
        .current_dir(temp.path())
        .arg("import")
        .args(args)
        .arg("--accept-partial"))
    .assert_success();
    assert!(!temp.path().join("out/MIGRATION.md").exists());
    let play = run(recite()
        .current_dir(temp.path().join("out"))
        .args(["play", "--ui", "plain"]));
    play.assert_success();
    play.assert_stdout_contains("Ring the fog bell.");
    assert!(!stdout(&play).contains("The harbour can hear us."));
}

#[test]
fn articy_refuses_missing_packages_and_traversal() {
    let temp = articy_fixture();
    let args = ["--from", "articy", "manifest.json"];
    fs::remove_file(temp.path().join("objects.json")).expect("remove package");
    let refused = refusal(temp.path(), &args);
    assert!(
        refused.contains("Missing manifest dependency `objects.json`"),
        "{refused}"
    );
    let manifest = temp.path().join("manifest.json");
    let source = fs::read_to_string(&manifest).expect("manifest");
    fs::write(manifest, source.replace("objects.json", "../objects.json"))
        .expect("set unsafe path");
    let refused = refusal(temp.path(), &args);
    assert!(
        refused.contains("Unsafe manifest dependency path"),
        "{refused}"
    );
}

#[cfg(unix)]
#[test]
fn articy_refuses_symlinked_package_files() {
    use std::os::unix::fs::symlink;

    let temp = articy_fixture();
    let outside = folder(&[("objects.json", "{}")]);
    let objects = temp.path().join("objects.json");
    fs::remove_file(&objects).expect("remove package");
    symlink(outside.path().join("objects.json"), objects).expect("make symlink");
    let refused = refusal(temp.path(), &["--from", "articy", "manifest.json"]);
    assert!(refused.contains("without symlinks"), "{refused}");
}
