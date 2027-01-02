use std::fs;
use std::path::{Path, PathBuf};

use recite_core::compiled::{
    FlatDialogue, decode_compiled_dialogue_messagepack, encode_compiled_dialogue,
};
use tempfile::{TempDir, tempdir};

use crate::support::{OutputExt, recite, run, write_file, write_project_manifest, write_recite};

const LEGACY: &[u8] = include_bytes!("../../../tests/support/literal_brackets_0_3_1.recitec");
const SCHEMA_INPUT: &str = "schema_version = 1\n\n[producer]\nid = \"inn\"\n";
const SOURCE: &str =
    ":: start default\n> bind=(name:string=$player_name) @greet\n  Welcome, {name}.\n-> END\n";
const PO: &str = "msgctxt \"greet\"\nmsgid \"Welcome, {name}.\"\nmsgstr \"Bienvenue, {name}.\"\n";

fn project(scenes: &str, generated: bool) -> (TempDir, PathBuf) {
    let temp = tempdir().unwrap();
    let source = "schema/inn.schema.toml";
    let json = if generated {
        "schema/generated/inn.schema.json"
    } else {
        "schema/inn.schema.json"
    };
    fs::create_dir_all(temp.path().join(json).parent().unwrap()).unwrap();
    write_project_manifest(
        temp.path(),
        &format!(
            "[project]\nschema = {json:?}\n[discovery]\ncatalogs = [\"locales/*.po\"]\nfixtures = [\"tests/*.toml\"]\n{scenes}"
        ),
    );
    write_file(temp.path(), source, SCHEMA_INPUT);
    run(recite()
        .current_dir(temp.path())
        .args(["schema", "export", "--schema", source, "--output", json]))
    .assert_success();
    write_recite(temp.path(), "dialogue/inn.recite", SOURCE);
    write_file(temp.path(), "locales/fr.po", PO);
    (temp, PathBuf::from(source))
}

fn scene(id: &str, asset: &str) -> String {
    format!("\n[[scenes]]\nid = {id:?}\nasset = {asset:?}\nblock = \"start\"\n")
}

fn binary(root: &Path, relative: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn nearest_project_plans_text_and_only_declared_assets_from_a_nested_directory() {
    let manifest = scene("main", "build/old.recitec")
        + &scene("same", "build/./old.recitec")
        + &scene("built", "build/current.recitec")
        + &scene("missing", "absent/missing.recitec");
    let (temp, schema) = project(&manifest, true);
    let root = temp.path();
    let legacy = binary(root, "build/old.recitec", LEGACY);
    let expected =
        encode_compiled_dialogue(&decode_compiled_dialogue_messagepack(LEGACY).unwrap()).unwrap();
    let current = binary(root, "build/current.recitec", &expected);
    let current_id = same_file::Handle::from_path(&current).unwrap();
    let archives = binary(root, "archive/unlisted.recitec", LEGACY);
    let old_rust = "fn result() -> recite_runtime::preview::ConditionAnswer { todo!() }\n";
    write_file(
        root,
        "Cargo.toml",
        "[package]\nname = \"inn\"\nversion = \"0.1.0\"\n",
    );
    let rust = write_file(root, "src/main.rs", old_rust);
    let fixture_before = concat!(
        "[dialogue]\nscene = \"main\"\n\n[choices]\n",
        "\n[interpolation_values]\nplayer_name = { string = \"Ari\" }\n",
    );
    let fixture = write_file(root, "tests/main.toml", fixture_before);
    let child = root.join("dialogue");
    let upgrade = || {
        let mut cmd = recite();
        cmd.current_dir(&child).arg("upgrade");
        cmd
    };

    let dry_run = run(upgrade().arg("--dry-run"));
    dry_run.assert_success();
    dry_run.assert_stderr_contains("would change dialogue/inn.recite");
    dry_run.assert_stderr_contains("Would write flat asset");
    dry_run.assert_stderr_contains("Run recite compile separately");
    for (path, original) in [
        (&legacy, LEGACY),
        (&current, expected.as_slice()),
        (&archives, LEGACY),
        (&fixture, fixture_before.as_bytes()),
        (&rust, old_rust.as_bytes()),
        (&root.join(&schema), SCHEMA_INPUT.as_bytes()),
    ] {
        assert_eq!(&fs::read(path).unwrap(), original);
    }
    assert!(
        fs::read_to_string(child.join("inn.recite"))
            .unwrap()
            .contains("bind=")
    );

    let upgraded = run(&mut upgrade());
    upgraded.assert_success();
    upgraded.assert_stderr_contains("declared input `player_name`");
    upgraded.assert_stderr_contains("changed tests/main.toml");
    upgraded.assert_stderr_contains("No compiled asset at");
    upgraded.assert_stderr_contains("Run recite compile separately");
    assert_eq!(
        String::from_utf8_lossy(&upgraded.stderr)
            .matches("Wrote flat asset")
            .count(),
        1
    );
    assert_eq!(fs::read(legacy).unwrap(), expected);
    assert_eq!(fs::read(&current).unwrap(), expected);
    assert_eq!(same_file::Handle::from_path(current).unwrap(), current_id);
    assert_eq!(fs::read(archives).unwrap(), LEGACY);
    assert!(!root.join("absent").exists());
    assert!(
        fs::read_to_string(root.join(schema))
            .unwrap()
            .contains("[inputs.player_name]")
    );
    assert!(
        fs::read_to_string(root.join("locales/fr.po"))
            .unwrap()
            .contains("{player_name}")
    );
    assert!(
        fs::read_to_string(rust)
            .unwrap()
            .contains("PreviewConditionResult")
    );
    assert!(!fs::read_to_string(fixture).unwrap().contains("[choices]"));
    let again = run(&mut upgrade());
    again.assert_success();
    assert!(!String::from_utf8_lossy(&again.stderr).contains("Wrote flat asset"));
    assert!(
        !String::from_utf8_lossy(&again.stderr)
            .lines()
            .any(|line| line.starts_with("changed "))
    );
}

#[test]
fn a_later_malformed_or_protected_asset_blocks_the_whole_plan() {
    let (temp, schema) = project(
        &(scene("first", "a.recitec") + &scene("last", "z.recitec")),
        false,
    );
    let root = temp.path();
    let first = binary(root, "a.recitec", LEGACY);
    let last = binary(root, "z.recitec", b"RECITEF\0");
    let source = root.join("dialogue/inn.recite");
    let before = fs::read(&source).unwrap();
    for args in [&["upgrade", "--dry-run"][..], &["upgrade"][..]] {
        run(recite().current_dir(root).args(args))
            .assert_failure()
            .assert_stderr_contains("z.recitec");
        assert_eq!(fs::read(&first).unwrap(), LEGACY);
        assert_eq!(fs::read(&source).unwrap(), before);
        assert_eq!(
            fs::read(root.join(&schema)).unwrap(),
            SCHEMA_INPUT.as_bytes()
        );
    }

    fs::write(&last, LEGACY).unwrap();
    let permissions = fs::metadata(&last).unwrap().permissions();
    let mut read_only = permissions.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&last, read_only).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_failure()
        .assert_stderr_contains("Cannot safely replace");
    assert_eq!(fs::read(first).unwrap(), LEGACY);
    assert_eq!(fs::read(source).unwrap(), before);
    fs::set_permissions(last, permissions).unwrap();
}

#[test]
fn two_matching_schema_candidates_hold_changes_until_a_source_is_named() {
    let (temp, schema) = project("", false);
    let root = temp.path();
    write_file(root, "schema/inn.toml", SCHEMA_INPUT);
    let script = root.join("dialogue/inn.recite");
    let before = fs::read(&script).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("keeps `bind=`");
    assert_eq!(fs::read(&script).unwrap(), before);
    run(recite()
        .current_dir(root)
        .arg("upgrade")
        .arg("--schema-source")
        .arg(schema))
    .assert_success()
    .assert_stderr_contains("declared input `player_name`");
    assert!(!fs::read_to_string(script).unwrap().contains("bind="));
}

#[test]
fn a_folder_scan_does_not_follow_a_manifest_error_or_convert_an_alias_twice() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let old = binary(root, "old.recitec", LEGACY);
    let other = root.join("another.recitec");
    fs::hard_link(&old, &other).unwrap();
    let manifest = write_file(root, "recite.project.toml", "format_version = 1\n[broken\n");
    run(recite().current_dir(root).arg("upgrade"))
        .assert_failure()
        .assert_stderr_contains("manifest");
    assert_eq!(fs::read(&old).unwrap(), LEGACY);
    fs::remove_file(manifest).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_failure()
        .assert_stderr_contains("another.recitec");
    assert_eq!(fs::read(&old).unwrap(), LEGACY);
    assert_eq!(fs::read(other).unwrap(), LEGACY);

    run(recite()
        .current_dir(root)
        .args(["upgrade", "--output", "new.recitec"]))
    .assert_failure();
    run(recite()
        .current_dir(root)
        .args(["upgrade", "old.recitec", "--schema-source", "inn.toml"]))
    .assert_failure();
    assert!(!root.join("new.recitec").exists());
    assert!(FlatDialogue::read(&fs::read(old).unwrap()).is_err());
}

#[test]
fn missing_manifest_in_a_clean_folder_reports_no_candidates() {
    let temp = tempdir().unwrap();
    binary(temp.path(), "archive/old.recitec", LEGACY);
    run(recite().current_dir(temp.path()).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("No Recite project or .recitec files");
    assert_eq!(
        fs::read(temp.path().join("archive/old.recitec")).unwrap(),
        LEGACY
    );
}

#[test]
fn a_game_generated_schema_is_not_edited_via_a_matching_toml() {
    let (temp, schema) = project("", false);
    let root = temp.path();
    let json = root.join("schema/inn.schema.json");
    let exported = fs::read_to_string(&json)
        .unwrap()
        .replace("\"standalone\"", "\"godot\"");
    fs::write(&json, &exported).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("keeps `bind=`");
    assert_eq!(fs::read_to_string(json).unwrap(), exported);
    assert_eq!(fs::read_to_string(root.join(schema)).unwrap(), SCHEMA_INPUT);
}

#[test]
fn an_incomplete_nearest_project_does_not_upgrade_a_local_binary() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let old = binary(root, "old.recitec", LEGACY);
    write_project_manifest(root, "[discovery]\nsource_roots = [\"nowhere\"]\n");
    run(recite().current_dir(root).arg("upgrade")).assert_failure();
    assert_eq!(fs::read(old).unwrap(), LEGACY);
}

#[cfg(unix)]
#[test]
fn a_dangling_manifest_or_binary_link_is_refused_before_conversion() {
    use std::os::unix::fs::symlink;

    let temp = tempdir().unwrap();
    let root = temp.path();
    let old = binary(root, "old.recitec", LEGACY);
    let manifest = root.join("recite.project.toml");
    symlink("missing.toml", &manifest).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_failure()
        .assert_stderr_contains("manifest");
    fs::remove_file(manifest).unwrap();
    symlink("never.recitec", root.join("z.recitec")).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_failure()
        .assert_stderr_contains("Symbolic links");
    assert_eq!(fs::read(old).unwrap(), LEGACY);
}

#[test]
fn a_conventional_schema_name_does_not_override_a_fingerprint_mismatch() {
    let (temp, schema) = project("", false);
    let root = temp.path();
    let mismatched = format!("{SCHEMA_INPUT}\n[inputs.unrelated]\ntype = \"bool\"\n");
    fs::write(root.join(&schema), &mismatched).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("keeps `bind=`");
    assert_eq!(fs::read_to_string(root.join(schema)).unwrap(), mismatched);
}

#[test]
fn a_parent_directory_target_requires_explicit_file_mode() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("project");
    let outside = binary(temp.path(), "old.recitec", LEGACY);
    write_project_manifest(&root, &scene("outside", "../old.recitec"));
    write_recite(
        &root,
        "dialogue/inn.recite",
        ":: start default\n> @greet\n  Welcome.\n-> END\n",
    );
    run(recite().current_dir(&root).arg("upgrade"))
        .assert_failure()
        .assert_stderr_contains("outside the project folder");
    assert_eq!(fs::read(&outside).unwrap(), LEGACY);
    run(recite().current_dir(&root).arg("upgrade").arg(&outside)).assert_success();
    FlatDialogue::read(&fs::read(outside).unwrap()).unwrap();
}
