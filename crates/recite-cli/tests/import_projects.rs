#![cfg(test)]
//! `recite import` with folders, project manifests, and multi-file stories.
use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

/// Files as their paths and contents, in a new folder.
fn folder(files: &[(&str, &str)]) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    for (path, contents) in files {
        write_file(temp.path(), path, contents);
    }
    temp
}

/// Imports `named` into `out`, and gives its sources and the block it starts at.
fn import(folder: &Path, named: &[&str]) -> (Vec<String>, String) {
    let import = run(recite()
        .current_dir(folder)
        .arg("import")
        .args(named)
        .args(["--accept-partial", "--output", "out"]));
    import.assert_success();
    let project = folder.join("out");
    let manifest = fs::read_to_string(project.join("recite.project.toml")).expect("manifest");
    let start = manifest
        .lines()
        .find_map(|line| line.strip_prefix("block = "));
    let mut files = Vec::new();
    list(&project.join("src"), "", &mut files);
    files.sort();
    let start = start.unwrap_or_else(|| panic!("no start in {manifest}"));
    (files, start.trim_matches('"').to_owned())
}

fn list(folder: &Path, before: &str, files: &mut Vec<String>) {
    for entry in fs::read_dir(folder).expect("folder") {
        let entry = entry.expect("entry");
        let name = format!("{before}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            list(&entry.path(), &format!("{name}/"), files);
        } else {
            files.push(name);
        }
    }
}

fn refusal(folder: &Path, named: &[&str]) -> String {
    let import = run(recite().current_dir(folder).arg("import").args(named));
    import.assert_failure();
    stderr(&import)
}

const YARN: &str = "title: Start\n---\nHi.\n<<jump Dock>>\n===\n";
const DOCK: &str = "title: Dock\n---\nWater.\n===\n";

#[test]
fn a_folder_is_a_story_that_starts_at_its_start() {
    let temp = folder(&[
        ("story/a/dock.yarn", DOCK),
        ("story/start.yarn", YARN),
        ("story/items.json", r#"[{"name": "loaf"}]"#),
    ]);
    for named in ["story", "./story/"] {
        let (files, start) = import(temp.path(), &[named]);
        assert_eq!(files, ["a/dock.recite", "start.recite"]);
        assert_eq!(start, "Start");
        fs::remove_dir_all(temp.path().join("out")).expect("remove");
    }
}

#[test]
fn a_folder_with_stories_from_two_tools_needs_to_know_which() {
    let temp = folder(&[("story/a.yarn", YARN), ("story/b.ink", "Hi.\n-> END\n")]);
    let refused = refusal(temp.path(), &["story"]);
    assert!(refused.contains("--from"), "{refused}");
    let (files, _) = import(temp.path(), &["story", "--from", "ink"]);
    assert_eq!(files, ["b.recite"]);
}

#[test]
fn a_folder_with_no_story_is_refused() {
    let temp = folder(&[("story/notes.txt", "Hi.")]);
    let refused = refusal(temp.path(), &["story"]);
    assert!(
        refused.contains("no dialogue to import in story"),
        "{refused}"
    );
}

#[test]
fn explicitly_named_hidden_sources_are_discoverable_after_import() {
    let temp = folder(&[(".story.yarn", DOCK)]);
    let (files, _) = import(temp.path(), &[".story.yarn"]);
    assert_eq!(files, ["_.story.recite"]);
    recite()
        .current_dir(temp.path())
        .args(["project", "validate", "out"])
        .assert_success();

    let clash = folder(&[(".story.yarn", DOCK), ("_.story.yarn", YARN)]);
    let error = refusal(
        clash.path(),
        &[".story.yarn", "_.story.yarn", "--output", "out"],
    );
    assert!(error.contains("src/_.story.recite"), "{error}");
    assert!(!clash.path().join("out").exists());
}

#[test]
fn a_yarn_spinner_project_says_which_scripts_it_has() {
    let project = r#"{
        "projectFileVersion": 3,
        "sourceFiles": ["Story/**/*.yarn", "../shared/*.yarn"],
        "excludeFiles": ["**/old/*"],
        "baseLanguage": "en"
    }"#;
    let files = [
        ("game/Bakery.yarnproject", project),
        ("game/Story/build/start.yarn", YARN),
        ("game/Story/old/start.yarn", YARN),
        ("game/tests/start.yarn", YARN),
        ("shared/dock.yarn", DOCK),
    ];
    for named in ["game/Bakery.yarnproject", "game"] {
        let temp = folder(&files);
        let (files, start) = import(temp.path(), &[named]);
        assert_eq!(
            files,
            ["game/Story/_build/start.recite", "shared/dock.recite"]
        );
        assert_eq!(start, "Start");
        recite()
            .current_dir(temp.path())
            .args(["project", "validate", "out"])
            .assert_success();
        let fixture = write_file(temp.path(), "run.toml", "[dialogue]\n");
        let output = run(recite()
            .arg("run")
            .arg(temp.path().join("out/build/main.recitec"))
            .args(["--block", &start, "--fixture"])
            .arg(fixture));
        output.assert_success();
        let transcript = stdout(&output);
        let start_line = transcript.find("Hi.").expect("line from Start");
        let dock_line = transcript.find("Water.").expect("line from Dock");
        assert!(start_line < dock_line, "{transcript}");
    }
}

#[test]
fn csv_dispatches_to_the_mapped_record_importer() {
    let temp = folder(&[
        (
            "lines.csv",
            "node,text,id\nStart,The signal returns.,signal\n",
        ),
        (
            "mapping.json",
            r#"{"block":"node","text":"text","id":"id"}"#,
        ),
    ]);
    for args in [
        &["lines.csv", "--mapping", "mapping.json"][..],
        &["lines.csv", "--from", "csv", "--mapping", "mapping.json"][..],
    ] {
        let (files, start) = import(temp.path(), args);
        assert_eq!(files, ["lines.recite"]);
        assert_eq!(start, "Start");
        let project = temp.path().join("out");
        let source = fs::read_to_string(project.join("src/lines.recite")).expect("imported CSV");
        assert!(!project.join("MIGRATION.md").exists());
        assert!(
            source.contains("> @signal\n  The signal returns."),
            "{source}"
        );
        fs::remove_dir_all(project).expect("remove imported project");
    }
}

#[test]
fn a_yarn_spinner_project_that_cannot_be_read_is_refused() {
    for (project, problem) in [
        ("sourceFiles", "can't read Bakery.yarnproject"),
        (r#"{"sourceFiles": ["/a.yarn"]}"#, "`/a.yarn`"),
        (r#"{"sourceFiles": ["b/*.yarn"]}"#, "no dialogue to import"),
    ] {
        let temp = folder(&[("Bakery.yarnproject", project), ("a.yarn", YARN)]);
        let refused = refusal(temp.path(), &["Bakery.yarnproject"]);
        assert!(refused.contains(problem), "{project}\n{refused}");
    }
}

/// Ink finds every file from the folder of the first one.
#[test]
fn an_ink_file_brings_the_files_it_includes() {
    let files = [
        (
            "ink/main.ink",
            "INCLUDE more/dock.ink\n// INCLUDE old.ink\n-> quay\n=== quay\nHi.\n-> dock\n",
        ),
        (
            "ink/more/dock.ink",
            "INCLUDE ../town.ink\nINCLUDE more/sea.ink\n=== dock\n-> sea\n",
        ),
        (
            "ink/more/sea.ink",
            "INCLUDE main.ink\n=== sea\nWater.\n-> town\n",
        ),
        ("town.ink", "=== town\nBye.\n-> END\n"),
        ("ink/old.ink", "=== old\nOld.\n-> END\n"),
    ];
    let temp = folder(&files[..4]);
    let (sources, start) = import(temp.path(), &["ink/main.ink"]);
    assert_eq!(
        sources,
        [
            "ink/main.recite",
            "ink/more/dock.recite",
            "ink/more/sea.recite",
            "town.recite"
        ],
        "`../town.ink` starts from the folder of `main.ink`"
    );
    assert_eq!(start, "quay");
}

#[test]
fn a_folder_of_ink_starts_at_the_file_that_includes_the_others() {
    let temp = folder(&[
        ("story/a.ink", "=== dock\nWater.\n-> END\n"),
        (
            "story/main.ink",
            "INCLUDE a.ink\n-> quay\n=== quay\nHi.\n-> dock\n",
        ),
    ]);
    let (files, start) = import(temp.path(), &["story"]);
    assert_eq!(files, ["a.recite", "main.recite"]);
    assert_eq!(start, "quay");
}

#[test]
fn the_instructions_check_what_was_imported() {
    let temp = folder(&[
        (
            "story/start.yarn",
            "title: Start\n---\nHi.\n<<once>>\nOh.\n<<endonce>>\n===\n",
        ),
        ("story/dock.yarn", DOCK),
    ]);
    import(temp.path(), &["story"]);
    let project = temp.path().join("out");
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    let command = "recite import ../story --from yarn --check .";
    assert!(instructions.contains(command), "{instructions}");
    let check = run(recite()
        .current_dir(&project)
        .args(["import", "../story", "--check", "."]));
    check.assert_failure();
    check.assert_stderr_contains("\"Oh.\" isn't in the project");
}

const TRANSLATED_YARN: &str = "title: Start\n---\nAda: Hi, {$name}. #line:hi\n\
     [plural value={$n} one=\"One loaf, {$n}\" other=\"% loaves\"/]. #line:loaves\n-> Bye. #line:bye\n===\n";
const FRENCH: &str = "language,id,text,file,node,lineNumber,lock,comment\n\
     fr,line:hi,\"Adèle: Salut, {0}.\",start.yarn,Start,3,,\n\
     fr,line:loaves,\"[plural value={0} one=\"\"Un pain, {1}\"\" other=\"\"% pains\"\"/].\",start.yarn,Start,4,,\n\
     fr,line:bye,(NEEDS UPDATE) Salut.,start.yarn,Start,5,,\n";

#[test]
fn a_yarn_spinner_project_brings_its_translations() {
    let project = r#"{
        "sourceFiles": ["**/*.yarn"],
        "baseLanguage": "de",
        "localisation": {
            "de": { "assets": "voices/de" },
            "fr": { "strings": "locales/fr.csv", "assets": "voices/fr" }
        }
    }"#;
    let temp = folder(&[
        ("game/Bakery.yarnproject", project),
        ("game/start.yarn", TRANSLATED_YARN),
        ("game/locales/fr.csv", FRENCH),
    ]);
    let imported = run(recite().current_dir(temp.path()).args([
        "import",
        "game",
        "--accept-partial",
        "--output",
        "out",
    ]));
    imported.assert_success();
    imported.assert_stderr_contains("game/locales/fr.csv:1:1");
    let project = temp.path().join("out");
    let read = |name| fs::read_to_string(project.join(name)).expect(name);
    let catalog = read("locales/fr.po");
    for text in [
        "msgstr \"Salut, {name}.\"",
        "msgstr[1] \"{n} pains.\"",
        "#, fuzzy\nmsgctxt \"bye\"",
        "msgid \"Ada\"\nmsgstr \"Adèle\"",
    ] {
        assert!(catalog.contains(text), "{text}\n{catalog}");
    }
    let manifest = read("recite.project.toml");
    assert!(manifest.contains("language = \"de\""), "{manifest}");
    assert!(
        manifest.contains("catalogs = [\"locales/*.po\"]"),
        "{manifest}"
    );
    run(recite().args(["project", "validate"]).arg(&project)).assert_success();
}

#[test]
fn a_missing_string_table_is_named() {
    let project = r#"{ "localisation": { "fr": { "strings": "fr.csv" } } }"#;
    let temp = folder(&[("game/a.yarnproject", project), ("game/a.yarn", YARN)]);
    let refused = refusal(temp.path(), &["game"]);
    assert!(refused.contains("game/fr.csv"), "{refused}");
}

#[test]
fn two_projects_in_a_folder_are_imported_one_at_a_time() {
    let temp = folder(&[
        ("game/a/a.yarnproject", "{}"),
        ("game/a/a.yarn", YARN),
        ("game/b/b.yarnproject", "{}"),
        ("game/b/b.yarn", DOCK),
    ]);
    let refused = refusal(temp.path(), &["game"]);
    let both = "game/a/a.yarnproject and game/b/b.yarnproject are separate projects";
    assert!(refused.contains(both), "{refused}");
    let (files, _) = import(temp.path(), &["game/b/b.yarnproject"]);
    assert_eq!(files, ["b.recite"]);
}

#[test]
fn a_twee_folder_with_one_story_can_span_files() {
    let temp = folder(&[
        (
            "story/metadata.twee",
            ":: StoryData\n{\"start\":\"Dock\"}\n",
        ),
        ("story/start.twee", ":: Start\nHello.\n"),
        ("story/dock.twee", ":: Dock\n[[Go->Start]]\n"),
    ]);
    let (files, start) = import(temp.path(), &["story"]);
    assert_eq!(files, ["dock.recite", "start.recite"]);
    assert_eq!(start, "Dock");
}

#[test]
fn a_translated_twee_export_folder_requires_selecting_one_story() {
    let temp = folder(&[
        (
            "story/quay.twee",
            ":: StoryTitle\nQuay\n\n:: StoryData\n{\"creator\":\"Recite\",\"ifid\":\"41CC5421-FDB4-4EBA-B72F-010203040506\",\"start\":\"Start\"}\n\n:: Start\nWelcome.\n",
        ),
        (
            "story/quay.fr.twee",
            ":: StoryTitle\nQuay (fr)\n\n:: StoryData\n{\"creator\":\"Recite\",\"ifid\":\"41CC5421-FDB4-4EBA-B72F-010203040507\",\"start\":\"Start\"}\n\n:: Start\nBienvenue.\n",
        ),
    ]);
    let refused = refusal(
        temp.path(),
        &[
            "story",
            "--from",
            "twee",
            "--output",
            "out",
            "--accept-partial",
        ],
    );
    for expected in ["quay.twee", "quay.fr.twee", "separately"] {
        assert!(refused.contains(expected), "{refused}");
    }
    assert!(!temp.path().join("out").exists());

    for (name, output, line) in [
        ("quay.twee", "quay.recite", "Welcome."),
        ("quay.fr.twee", "quay.fr.recite", "Bienvenue."),
    ] {
        let path = format!("story/{name}");
        let (files, start) = import(temp.path(), &[&path]);
        assert_eq!(files, [output]);
        assert_eq!(start, "Start");
        let project = temp.path().join("out");
        let source = fs::read_to_string(project.join("src").join(output)).expect("source");
        assert!(source.contains(line), "{source}");
        fs::remove_dir_all(project).expect("remove");
    }
}

#[test]
fn a_twee_file_with_a_missing_explicit_start_cannot_be_written() {
    let temp = folder(&[(
        "original.twee",
        ":: StoryTitle\nOriginal\n\n:: StoryData\n{\"start\":\"missing\"}\n\n:: Start\nHello.\n",
    )]);
    let refused = refusal(
        temp.path(),
        &["original.twee", "--output", "out", "--accept-partial"],
    );
    for expected in ["RECITE_IMPORT001", "original.twee:4:1", "missing"] {
        assert!(refused.contains(expected), "{refused}");
    }
    assert!(!temp.path().join("out").exists());
}

#[test]
fn partial_json_with_an_unknown_speaker_needs_repair() {
    let temp = folder(&[
        (
            "data.json",
            r#"[{"node":"start","text":"Hi.","speaker":"operatr"}]"#,
        ),
        (
            "mapping.json",
            r#"{"block":"node","text":"text","speaker":"speaker"}"#,
        ),
        (
            "schema.json",
            "{\n  \"schema_version\": 1, \"speakers\": {\"operator\":{\"display_name\":\"Operator\"}}\n}\n",
        ),
    ]);
    let root = temp.path();
    let import = || {
        let mut command = recite();
        command.current_dir(root).args([
            "import",
            "data.json",
            "--mapping",
            "mapping.json",
            "--schema",
            "schema.json",
        ]);
        command
    };
    run(import().args(["--format", "structured"])).assert_success();
    assert_eq!(root.read_dir().unwrap().count(), 3);
    run(import().args(["--format", "structured", "--output", "partial"])).assert_failure();
    assert!(!root.join("partial").exists());

    for format in ["human", "structured"] {
        let mut command = import();
        command.args([
            "--format",
            format,
            "--output",
            "partial",
            "--accept-partial",
        ]);
        fs::write(root.join("partial"), "keep").unwrap();
        run(&mut command).assert_failure();
        assert_eq!(fs::read(root.join("partial")).unwrap(), b"keep");
        fs::remove_file(root.join("partial")).unwrap();

        let output = run(&mut command);
        output.assert_success();
        assert!(root.join("partial/recite.project.toml").is_file());
        assert!(!root.join("partial/MIGRATION.md").exists());
        assert!(!root.join("partial/build/main.recitec").exists());
        assert_eq!(
            fs::read(root.join("partial/schema.json")).unwrap(),
            fs::read(root.join("schema.json")).unwrap(),
        );
        output.assert_stderr_not_contains("recite play");
        fs::remove_dir_all(root.join("partial")).unwrap();
        assert_eq!(root.read_dir().unwrap().count(), 3);
    }
}
