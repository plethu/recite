//! Import the same dialogue as a one-scene or multi-scene project.
use std::ffi::OsString;
use std::fs;
use std::process::ExitCode;

use recite_core::compiled::FlatDialogue;
use serde_json::json;
use tempfile::TempDir;

pub(crate) struct Input {
    root: TempDir,
    scenes: usize,
    pub(crate) args: Vec<OsString>,
}

const BLOCKS: usize = 12;
const LINES: usize = 32;

pub(crate) fn prepare(scenes: usize) -> Input {
    let root =
        tempfile::tempdir().unwrap_or_else(|error| panic!("import fixture directory: {error}"));
    let input = root.path().join("dialogue.json");
    let output = root.path().join("project");
    let files: Vec<_> = (0..BLOCKS)
        .map(|block| {
            let statements: Vec<_> = (0..LINES)
                .map(|line| {
                    json!({
                        "type": "line",
                        "id": format!("line_{block}_{line}"),
                        "text": format!("Message {line} from station {block}.")
                    })
                })
                .collect();
            json!({
                "path": format!("src/station_{block}.recite"),
                "blocks": [{
                    "id": format!("station_{block}"),
                    "default": block == 0,
                    "statements": statements
                }]
            })
        })
        .collect();
    let scenes_json: Vec<_> = (0..scenes)
        .map(|index| json!({"id": format!("scene_{index}"), "block": format!("station_{index}")}))
        .collect();
    let document = json!({
        "format": "recite-dialogue",
        "format_version": 1,
        "name": "Stations",
        "language": "en",
        "files": files,
        "scenes": scenes_json
    });
    fs::write(&input, document.to_string())
        .unwrap_or_else(|error| panic!("write import fixture: {error}"));
    let args = [
        "recite".into(),
        "import".into(),
        input.into_os_string(),
        "--output".into(),
        output.into_os_string(),
    ]
    .into();
    Input { root, scenes, args }
}

pub(crate) fn validate((input, status): (Input, ExitCode)) {
    assert_eq!(status, ExitCode::SUCCESS);
    let project = input.root.path().join("project");
    let build = project.join("build");
    assert_eq!(
        build
            .read_dir()
            .unwrap_or_else(|error| panic!("imported assets: {error}"))
            .count(),
        input.scenes
    );
    let first = fs::read(build.join("scene_0.recitec"))
        .unwrap_or_else(|error| panic!("first scene: {error}"));
    let asset =
        FlatDialogue::read(&first).unwrap_or_else(|error| panic!("valid compiled asset: {error}"));
    let dialogue = asset
        .materialize_dialogue()
        .unwrap_or_else(|error| panic!("valid compiled asset: {error}"));
    assert_eq!(dialogue.blocks.len(), BLOCKS);
    assert_eq!(dialogue.lines.len(), BLOCKS * LINES);
    assert!(dialogue.lines.iter().any(|line| {
        line.id.as_str() == "line_11_31" && line.source_text == "Message 31 from station 11."
    }));
    let fingerprint = asset
        .fingerprint_ignoring_asset_ids()
        .unwrap_or_else(|error| panic!("first scene tables: {error}"));
    for index in 0..input.scenes {
        let name = format!("scene_{index}.recitec");
        let bytes =
            fs::read(build.join(&name)).unwrap_or_else(|error| panic!("scene asset: {error}"));
        let scene = FlatDialogue::read(&bytes)
            .unwrap_or_else(|error| panic!("scene header and tables: {error}"));
        let header = scene.header();
        assert_eq!(header.asset_id(), format!("build/{name}"));
        assert_eq!(header.source_map_id(), format!("build/{name}.map"));
        assert_eq!(
            scene
                .fingerprint_ignoring_asset_ids()
                .unwrap_or_else(|error| panic!("canonical scene: {error}")),
            fingerprint
        );
    }
}
