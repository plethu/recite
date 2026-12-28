use tempfile::TempDir;

use super::*;

#[test]
fn stories_are_grouped_by_tool_and_other_json_is_told_apart() {
    let root = TempDir::new().expect("tempdir");
    let write = |path: &str, text: &str| {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(path, text).expect("write");
    };
    write("dialogue/market.yarn", "");
    write("dialogue/intro.yarn", "");
    write("notes.twee", "");
    write("lines.json", r#"[{"node": "Start", "text": "Hello."}]"#);
    write("exported/harbour.json", r#"{"format": "recite-dialogue"}"#);
    write("mapping.json", r#"{"block": "node", "text": "text"}"#);
    write("schema.json", "{}");
    write("package.json", r#"{"name": "game"}"#);
    write("empty.csv", "");
    write("build/old.yarn", "");
    write(".drafts/hidden.ink", "");

    let found = discover(root.path(), MAX_DEPTH).expect("discovered");
    let at = |path: &str| root.path().join(path);
    assert_eq!(
        found.stories,
        [
            Group {
                family: Family::Yarn,
                files: vec![at("dialogue/intro.yarn"), at("dialogue/market.yarn")],
                is_project: false,
            },
            Group::project(Family::Json, at("exported/harbour.json")),
            Group {
                family: Family::Json,
                files: vec![at("lines.json")],
                is_project: false,
            },
            Group {
                family: Family::Twee,
                files: vec![at("notes.twee")],
                is_project: false,
            },
        ]
    );
    assert_eq!(found.schemas, [at("schema.json")]);
    assert_eq!(found.mappings, [at("mapping.json")]);
}

#[test]
fn a_yarn_spinner_project_stands_for_the_scripts() {
    let root = TempDir::new().expect("tempdir");
    for path in ["a.yarn", "b.yarn", "Bakery.yarnproject"] {
        fs::write(root.path().join(path), "").expect("write");
    }
    let found = discover(root.path(), MAX_DEPTH).expect("discovered");
    let project = root.path().join("Bakery.yarnproject");
    assert_eq!(found.stories, [Group::project(Family::Yarn, project)]);
}
