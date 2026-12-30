//! Scene validation shared by project export targets.

use std::path::Path;

use tempfile::TempDir;

use crate::support::*;

const TARGETS: [&str; 4] = ["ink", "json", "twee", "yarn"];
const MANIFEST: &str = concat!(
    "format_version = 1\n",
    "[project]\n",
    "schema = \"schema.json\"\n",
    "[[scenes]]\n",
    "id = \"opening\"\n",
    "asset = \"build/main.recitec\"\n",
    "block = \"start\"\n",
    "participants = [\"hazel\", \"rowan\"]\n",
);

fn project(root: &Path, manifest: &str) {
    let project = root.join("project");
    write_project_manifest(&project, manifest);
    write_file(
        &project,
        "schema.json",
        &schema_manifest(["hazel", "rowan"]),
    );
    write_recite(&project, "src/start.recite", project_source());
}

#[test]
fn rejects_scene_blocks_missing_from_the_exported_sources() {
    let manifest = MANIFEST.replace("block = \"start\"", "block = \"missing\"");
    assert_invalid_scene(&manifest, "RECITE_PROJECT004", 7, "unknown block 'missing'");
}

#[test]
fn rejects_duplicate_scene_ids_before_export() {
    let (_, scene) = MANIFEST.split_once("[[scenes]]").expect("scene");
    let manifest = format!("{MANIFEST}[[scenes]]{scene}");
    assert_invalid_scene(
        &manifest,
        "RECITE_PROJECT002",
        10,
        "duplicate scene id 'opening'",
    );
}

#[test]
fn rejects_scene_participants_missing_from_the_schema() {
    let manifest = MANIFEST.replace("\"rowan\"", "\"missing\"");
    assert_invalid_scene(
        &manifest,
        "RECITE_PROJECT008",
        8,
        "unknown participant 'missing'",
    );
}

fn assert_invalid_scene(manifest: &str, code: &str, line: u32, message: &str) {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    project(root, manifest);

    for target in TARGETS {
        for format in ["human", "structured"] {
            for write in [false, true] {
                let mut command = recite();
                command
                    .current_dir(root)
                    .args(["export", "project", "--to", target, "--format", format]);
                if write {
                    command.args(["--output", "out", "--accept-partial"]);
                }
                let output = run(&mut command);
                assert_diagnostic_failure(&output);
                assert!(!root.join("out").exists());
                assert!(!root.join(format!("project-{target}")).exists());
                if format == "structured" {
                    let records = records(&output);
                    let result = records.last().expect("command result");
                    assert_eq!(result["event"], "command.result");
                    assert_eq!(result["status"], "content_diagnostics");
                    let diagnostics = result["data"]["diagnostics"]
                        .as_array()
                        .expect("diagnostics");
                    assert_eq!(diagnostics.len(), 1, "{result}");
                    let diagnostic = &diagnostics[0];
                    assert_eq!(diagnostic["code"], code);
                    let path = diagnostic["span"]["file"].as_str().expect("manifest path");
                    assert!(
                        Path::new(path).ends_with("project/recite.project.toml"),
                        "{diagnostic}"
                    );
                    assert_eq!(diagnostic["span"]["start"]["line"], line);
                    assert_eq!(diagnostic["span"]["start"]["column"], 1);
                } else {
                    output.assert_stderr_contains(&format!("[{code}]"));
                    output.assert_stderr_contains(&format!("recite.project.toml:{line}:1"));
                    output.assert_stderr_contains(message);
                    output.assert_stderr_not_contains("becomes");
                }
            }
        }
    }
    assert!(!root.join("project/build").exists());
}

#[test]
fn valid_scene_exports_without_a_build_folder() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    project(root, MANIFEST);

    for target in TARGETS {
        recite()
            .current_dir(root)
            .args(["export", "project", "--to", target])
            .assert_success();
        assert!(!root.join(format!("project-{target}")).exists());
        recite()
            .current_dir(root)
            .args([
                "export",
                "project",
                "--to",
                target,
                "--format",
                "structured",
            ])
            .args(["--output", target, "--accept-partial"])
            .assert_success();
        assert!(root.join(target).is_dir());
    }
    assert!(!root.join("project/build").exists());
}

#[test]
fn yarn_file_ancestor_collision_is_refused_before_publication() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    project(root, MANIFEST);
    write_file(
        &root.join("project"),
        "src/room.recite",
        ":: room\n> @hello\n  Hello.\n-> END\n",
    );
    write_file(
        &root.join("project"),
        "src/room.yarn/door.recite",
        ":: floor\n> @door\n  Door.\n-> END\n",
    );

    for format in ["human", "structured"] {
        for write in [false, true, true] {
            let mut command = recite();
            command
                .current_dir(root)
                .args(["export", "project", "--to", "yarn", "--format", format]);
            if write {
                command.args(["--output", "out", "--accept-partial"]);
            }
            let output = run(&mut command);
            output.assert_failure();
            let text = if format == "human" {
                stderr(&output)
            } else {
                stdout(&output)
            };
            assert!(text.contains("room.yarn"), "{text}");
            assert!(!root.join("out").exists());
            assert!(!root.join("project-yarn").exists());
        }
    }
    std::fs::rename(
        root.join("project/src/room.yarn"),
        root.join("project/src/annex"),
    )
    .unwrap();
    let write = || {
        let mut command = recite();
        command.current_dir(root).args([
            "export",
            "project",
            "--to",
            "yarn",
            "--output",
            "out",
            "--accept-partial",
        ]);
        command
    };
    std::fs::create_dir(root.join("out")).unwrap();
    run(&mut write()).assert_failure();
    assert_eq!(root.join("out").read_dir().unwrap().count(), 0);
    std::fs::remove_dir(root.join("out")).unwrap();
    run(&mut write()).assert_success();
    assert!(root.join("out/room.yarn").is_file());
    assert!(root.join("out/annex/door.yarn").is_file());
    assert_eq!(root.read_dir().unwrap().count(), 2);
}
