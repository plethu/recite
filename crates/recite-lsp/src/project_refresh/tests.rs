use std::fs;
use std::path::Path;
use std::sync::Arc;

use lsp_types::Uri;
use recite_ui::UiCatalog;
use serde_json::json;
use tempfile::TempDir;

use crate::paths::{file_path_to_uri, stable_path_identity};
use crate::workspace::{DiagnosticRefresh, LspWorkspace, WorkspaceConfig};

fn write(root: &Path, relative: &str, text: &str) -> Uri {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    file_path_to_uri(&path).unwrap()
}

/// A project of `files` dialogue files in `story/`.
fn project(files: usize) -> (TempDir, LspWorkspace) {
    let directory = TempDir::new().unwrap();
    write(
        directory.path(),
        "recite.project.toml",
        "format_version = 1\n",
    );
    for index in 0..files {
        write(
            directory.path(),
            &format!("story/part_{index}.recite"),
            &format!(":: part_{index}\n"),
        );
    }
    let workspace = workspace(&[directory.path()]);
    (directory, workspace)
}

fn workspace(folders: &[&Path]) -> LspWorkspace {
    let folders = folders
        .iter()
        .map(|folder| json!({ "uri": file_path_to_uri(folder).unwrap(), "name": "folder" }))
        .collect::<Vec<_>>();
    let params =
        serde_json::from_value(json!({ "workspaceFolders": folders, "capabilities": {} })).unwrap();
    LspWorkspace::with_ui_catalog(
        WorkspaceConfig::from_initialize_params(&params),
        UiCatalog::load_default().unwrap(),
    )
    .unwrap()
}

/// How many times refreshing `uris` read the project and rebuilt the workspace.
fn work(workspace: &mut LspWorkspace, uris: &[Uri]) -> (usize, u64) {
    let (rereads, generation) = (workspace.project_rereads(), workspace.generation.0);
    workspace.refresh_files(uris);
    (
        workspace.project_rereads() - rereads,
        workspace.generation.0 - generation,
    )
}

fn blocks(workspace: &LspWorkspace) -> Vec<String> {
    workspace
        .snapshot()
        .summaries()
        .iter()
        .flat_map(|summary| summary.blocks.iter().map(|block| block.name.clone()))
        .collect()
}

#[test]
fn a_hundred_changes_read_and_rebuild_the_project_once() {
    let (directory, mut workspace) = project(100);
    let uris = (0..100)
        .map(|index| {
            write(
                directory.path(),
                &format!("story/part_{index}.recite"),
                &format!(":: changed_{index}\n"),
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(work(&mut workspace, &uris), (1, 1));
    let blocks = blocks(&workspace);
    assert_eq!(blocks.len(), 100);
    assert!(blocks.iter().all(|block| block.starts_with("changed_")));
}

#[test]
fn a_manifest_and_the_files_it_adds_are_read_together() {
    let (directory, mut workspace) = project(2);
    let uris = [
        write(directory.path(), "extra/more.recite", ":: more\n"),
        write(
            directory.path(),
            "recite.project.toml",
            "format_version = 1\n[discovery]\nsource_roots = [\"extra\"]\n",
        ),
    ];

    assert_eq!(work(&mut workspace, &uris), (1, 1));
    assert_eq!(blocks(&workspace), ["more"]);
}

#[test]
fn files_that_cannot_affect_a_project_are_not_worth_reading_it() {
    let (directory, mut workspace) = project(1);
    let mut uris = (0..20)
        .map(|index| {
            write(
                directory.path(),
                &format!("art/{index}.png.import"),
                "[remap]\n",
            )
        })
        .collect::<Vec<_>>();
    uris.push(write(directory.path(), "LICENSE", "MIT\n"));
    uris.push(write(
        directory.path(),
        "node_modules/x/scene.recite",
        ":: x\n",
    ));
    uris.push(file_path_to_uri(&directory.path().join("node_modules/x")).unwrap());

    assert_eq!(work(&mut workspace, &uris), (0, 0));
}

#[test]
fn catalogues_and_folders_can_affect_a_project() {
    let (directory, mut workspace) = project(1);
    let catalogue = write(directory.path(), "locale/fr.po", "");
    assert_eq!(work(&mut workspace, &[catalogue]), (1, 1));

    for name in ["act two", "act.three"] {
        let folder = directory.path().join(name);
        let uri = file_path_to_uri(&folder).unwrap();
        write(&folder, "scene.recite", ":: scene\n");
        assert_eq!(work(&mut workspace, std::slice::from_ref(&uri)), (1, 1));
        assert_eq!(blocks(&workspace), ["scene", "part_0"]);

        fs::remove_dir_all(&folder).unwrap();
        let scene = file_path_to_uri(&folder.join("scene.recite")).unwrap();
        let refreshes = workspace.refresh_files([&uri]);
        assert_eq!(blocks(&workspace), ["part_0"]);
        assert!(
            matches!(&refreshes[..], [DiagnosticRefresh::Clear { uri, .. }] if *uri == scene),
            "{refreshes:?}"
        );
    }
}

#[test]
fn an_edit_shares_the_last_reading_of_the_project() {
    let (directory, mut workspace) = project(2);
    let uri = file_path_to_uri(&directory.path().join("story/part_0.recite")).unwrap();
    let saved = Arc::clone(&workspace.saved);
    workspace.open_refreshes(&uri, 1, ":: open\n".to_owned());

    assert!(Arc::ptr_eq(&workspace.saved, &saved));
    assert_eq!(blocks(&workspace), ["open", "part_1"]);
}

#[test]
fn files_move_to_a_project_whose_manifest_appears_beside_them() {
    let (directory, _) = project(2);
    let story = directory.path().join("story");
    let mut workspace = workspace(&[directory.path(), &story]);
    let open = file_path_to_uri(&story.join("part_0.recite")).unwrap();
    let closed = file_path_to_uri(&story.join("part_1.recite")).unwrap();
    workspace.open_refreshes(&open, 1, ":: open\n".to_owned());
    let outer = stable_path_identity(&directory.path().canonicalize().unwrap());
    let inner = stable_path_identity(&story.canonicalize().unwrap());
    for uri in [&open, &closed] {
        assert_eq!(workspace.query_partition_for_uri(uri), Some(outer.as_str()));
    }

    let manifest = write(&story, "recite.project.toml", "format_version = 1\n");
    workspace.refresh_files([&manifest]);

    for uri in [&open, &closed] {
        assert_eq!(workspace.query_partition_for_uri(uri), Some(inner.as_str()));
    }
    assert_eq!(blocks(&workspace), ["open", "part_1"]);
}

/// The URIs whose diagnostics a refresh publishes or clears.
fn touched(refreshes: &[DiagnosticRefresh]) -> Vec<&Uri> {
    refreshes.iter().map(DiagnosticRefresh::uri).collect()
}

fn manifest_codes(workspace: &LspWorkspace) -> Vec<String> {
    workspace
        .saved
        .manifest_diagnostics()
        .values()
        .flat_map(|manifest| &manifest.diagnostics)
        .map(|diagnostic| diagnostic.code.to_string())
        .collect()
}

#[test]
fn closing_a_file_reports_the_files_that_left_with_it() {
    for broken_manifest in [false, true] {
        let (directory, mut workspace) = project(2);
        let open = file_path_to_uri(&directory.path().join("story/part_0.recite")).unwrap();
        let other = file_path_to_uri(&directory.path().join("story/part_1.recite")).unwrap();
        workspace.open_refreshes(&open, 1, ":: open\n".to_owned());
        let manifest = broken_manifest.then(|| {
            write(
                directory.path(),
                "recite.project.toml",
                "format_version = [\n",
            )
        });
        if !broken_manifest {
            fs::remove_dir_all(directory.path().join("story")).unwrap();
        }

        let refreshes = workspace.close(&open);

        let touched = touched(&refreshes);
        for uri in [Some(&open), Some(&other), manifest.as_ref()]
            .into_iter()
            .flatten()
        {
            assert_eq!(
                touched.iter().filter(|touched| **touched == uri).count(),
                1,
                "{refreshes:?}"
            );
        }
        assert_eq!(blocks(&workspace), [""; 0]);
    }
}

#[test]
fn a_source_folder_that_appears_brings_its_schema() {
    let directory = TempDir::new().unwrap();
    write(
        directory.path(),
        "recite.project.toml",
        "format_version = 1\n[project]\nschema = \"schema.json\"\n[discovery]\nsource_roots = [\"story\"]\n",
    );
    write(directory.path(), "schema.json", "{\"schema_version\":1}");
    let mut workspace = workspace(&[directory.path()]);
    assert_eq!(manifest_codes(&workspace), ["RECITE_CONFIG105"]);

    let scene = write(directory.path(), "story/scene.recite", ":: scene\n");
    assert_eq!(work(&mut workspace, &[scene]), (1, 1));

    assert_eq!(manifest_codes(&workspace), [""; 0]);
    assert_eq!(blocks(&workspace), ["scene"]);
    assert!(workspace.schema().schema().is_some());
}

#[cfg(unix)]
mod links {
    use std::os::unix::fs::symlink;

    use super::*;

    const SCHEMA_MANIFEST: &str = "format_version = 1\n[project]\nschema = \"schema.json\"\n[discovery]\nsource_roots = [\".\"]\n";

    #[test]
    fn a_schema_that_moves_in_or_out_of_the_project_is_loaded_or_refused() {
        let (directory, outside) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        write(outside.path(), "schema.json", "{\"schema_version\":1}");
        write(directory.path(), "recite.project.toml", SCHEMA_MANIFEST);
        let schema = directory.path().join("schema.json");
        let uri = file_path_to_uri(&schema).unwrap();
        let link = || symlink(outside.path().join("schema.json"), &schema).unwrap();
        link();
        let mut workspace = workspace(&[directory.path()]);
        assert_eq!(manifest_codes(&workspace), ["RECITE_CONFIG120"]);

        fs::remove_file(&schema).unwrap();
        fs::write(&schema, "{\"schema_version\":1}").unwrap();
        assert_eq!(work(&mut workspace, std::slice::from_ref(&uri)), (1, 1));
        assert_eq!(manifest_codes(&workspace), [""; 0]);
        assert!(workspace.schema().schema().is_some());

        fs::remove_file(&schema).unwrap();
        link();
        assert_eq!(work(&mut workspace, &[uri]), (1, 1));
        assert_eq!(manifest_codes(&workspace), ["RECITE_CONFIG120"]);
        assert!(workspace.schema().schema().is_none());
    }

    #[test]
    fn a_folder_link_with_a_dot_in_its_name_stops_being_reported_when_deleted() {
        let (directory, _) = project(1);
        let outside = TempDir::new().unwrap();
        let folder = directory.path().join("act.one");
        symlink(outside.path(), &folder).unwrap();
        let mut workspace = workspace(&[directory.path()]);
        assert_eq!(manifest_codes(&workspace), ["RECITE_CONFIG114"]);

        fs::remove_file(&folder).unwrap();
        workspace.refresh_files([&file_path_to_uri(&folder).unwrap()]);
        assert_eq!(manifest_codes(&workspace), [""; 0]);
    }

    #[test]
    fn a_linked_source_root_that_is_deleted_is_reported() {
        let directory = TempDir::new().unwrap();
        write(
            directory.path(),
            "recite.project.toml",
            "format_version = 1\n[discovery]\nsource_roots = [\"story.d\"]\n",
        );
        write(directory.path(), "real/scene.recite", ":: scene\n");
        let link = directory.path().join("story.d");
        symlink(directory.path().join("real"), &link).unwrap();
        let mut workspace = workspace(&[directory.path()]);
        assert_eq!(blocks(&workspace), ["scene"]);

        fs::remove_file(&link).unwrap();
        workspace.refresh_files([&file_path_to_uri(&link).unwrap()]);
        assert_eq!(manifest_codes(&workspace), ["RECITE_CONFIG105"]);
        assert_eq!(blocks(&workspace), [""; 0]);
    }

    #[test]
    fn a_linked_manifest_is_read_again_when_its_target_changes() {
        let (directory, _) = project(1);
        let manifest = directory.path().join("recite.project.toml");
        fs::remove_file(&manifest).unwrap();
        write(directory.path(), "config/game.toml", "format_version = 1\n");
        symlink(directory.path().join("config/game.toml"), &manifest).unwrap();
        let mut workspace = workspace(&[directory.path()]);
        assert_eq!(blocks(&workspace), ["part_0"]);

        for (text, expected) in [
            ("format_version = [\n", vec![]),
            ("format_version = 1\n", vec!["part_0"]),
        ] {
            let target = write(directory.path(), "config/game.toml", text);
            workspace.refresh_files([&target]);
            assert_eq!(blocks(&workspace), expected);
        }
    }

    #[test]
    fn closing_a_file_opened_through_a_link_clears_the_link() {
        let (directory, _) = project(1);
        let links = TempDir::new().unwrap();
        let link = links.path().join("game");
        symlink(directory.path(), &link).unwrap();
        let mut workspace = workspace(&[&link]);
        let uri = file_path_to_uri(&link.join("story/part_0.recite")).unwrap();
        workspace.open_refreshes(&uri, 1, "oops\n".to_owned());

        let refreshes = workspace.close(&uri);
        assert!(
            refreshes
                .iter()
                .any(|refresh| matches!(refresh, DiagnosticRefresh::Clear { uri: cleared, .. } if *cleared == uri)),
            "{refreshes:?}"
        );
    }

    #[test]
    fn closing_one_of_two_paths_to_a_file_reports_each_path_once() {
        let (directory, _) = project(1);
        let links = TempDir::new().unwrap();
        let link = links.path().join("game");
        symlink(directory.path(), &link).unwrap();
        let mut uris = [&link, directory.path()]
            .map(|root| file_path_to_uri(&root.join("story/part_0.recite")).unwrap());
        uris.sort_by_key(|uri| uri.as_str().to_owned());
        // Only the first path in order is reported on, so each has to be closed in turn.
        for closed in &uris {
            let mut workspace = workspace(&[directory.path()]);
            for uri in &uris {
                workspace.open_refreshes(uri, 1, "oops\n".to_owned());
            }

            let refreshes = workspace.close(closed);

            let mut touched = touched(&refreshes);
            touched.sort_by_key(|uri| uri.as_str());
            assert_eq!(touched, uris.iter().collect::<Vec<_>>(), "{refreshes:?}");
        }
    }
}
