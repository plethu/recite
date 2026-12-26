//! A runtime fixture open beside the dialogue it plays.

use crate::support;

use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use support::stdio::{StdioHarness, file_uri};

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[discovery]\nfixtures = [\"tests/*.toml\"]\n\n",
    "[[scenes]]\nid = \"desk\"\nasset = \"build/desk.recitec\"\nblock = \"start\"\n",
    "participants = [\"mara\"]\n",
);
const SCENE: &str = concat!(
    ":: start default speaker=mara\n",
    "> @greeting\n  Can I help?\n",
    "  ? @wait\n    Hey, wait!\n    -> start\n",
    "  ? @ask_room\n    I need a room.\n    -> END\n",
);
const ELSEWHERE: &str = concat!(
    ":: cellar speaker=mara\n",
    "? @light\n  Light a match.\n  -> END\n",
);

struct Project {
    root: TempDir,
    harness: StdioHarness,
}

impl Project {
    fn start(fixtures: &[(&str, &str)]) -> Self {
        let root = TempDir::new().expect("temporary project");
        write(root.path(), "recite.project.toml", MANIFEST);
        write(root.path(), "desk.recite", SCENE);
        write(root.path(), "elsewhere.recite", ELSEWHERE);
        for (path, text) in fixtures {
            write(root.path(), path, text);
        }
        let harness = StdioHarness::start(&json!({
            "capabilities": {},
            "workspaceFolders": [{ "uri": file_uri(root.path()), "name": "desk" }]
        }));
        Self { root, harness }
    }

    fn uri(&self, path: &str) -> String {
        file_uri(&self.root.path().canonicalize().expect("root").join(path))
    }

    fn open(&mut self, path: &str, text: &str) -> Value {
        let uri = self.uri(path);
        self.harness.did_open(&uri, 1, text);
        self.harness.diagnostics(&uri)["diagnostics"].clone()
    }

    fn at(&mut self, method: &str, path: &str, line: u32, character: u32) -> Value {
        self.request(method, path, line, character, &json!({}))
    }

    fn request(
        &mut self,
        method: &str,
        path: &str,
        line: u32,
        character: u32,
        extra: &Value,
    ) -> Value {
        let mut params = json!({
            "textDocument": { "uri": self.uri(path) },
            "position": { "line": line, "character": character }
        });
        for (key, value) in extra.as_object().expect("request parameters") {
            params[key] = value.clone();
        }
        self.harness.request_result(method, &params)
    }
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    std::fs::write(path, text).expect("project file");
}

fn range(line: u32, start: u32, end: u32) -> Value {
    json!({
        "start": { "line": line, "character": start },
        "end": { "line": line, "character": end }
    })
}

#[test]
fn a_scene_the_project_does_not_declare_is_reported() {
    let mut project = Project::start(&[]);
    let diagnostics = project.open(
        "tests/desk.toml",
        "[dialogue]\nscene = \"dsek\"\nchoices = [\"wait\"]\n",
    );
    let reported = diagnostics.as_array().expect("diagnostics");
    assert_eq!(reported.len(), 1, "{diagnostics}");
    assert_eq!(reported[0]["code"], "RECITE_PROJECT012");
    assert_eq!(reported[0]["range"], range(1, 9, 13));
    project.harness.finish();
}

#[test]
fn a_choice_no_run_could_take_is_reported_where_it_is_listed() {
    let mut project = Project::start(&[]);
    let diagnostics = project.open(
        "tests/desk.toml",
        "[dialogue]\nchoices = [\"wayt\", \"light\", \"wait\"]\n",
    );
    let reported = diagnostics.as_array().expect("diagnostics");
    assert_eq!(reported.len(), 2, "{diagnostics}");
    assert_eq!(reported[0]["code"], "RECITE_PROJECT009");
    assert_eq!(reported[0]["range"], range(1, 12, 16));
    assert_eq!(reported[1]["code"], "RECITE_PROJECT010");
    assert_eq!(reported[1]["range"], range(1, 20, 25));
    assert_eq!(
        reported[1]["relatedInformation"][0]["location"]["uri"],
        project.uri("elsewhere.recite")
    );

    let fixture = project.uri("tests/desk.toml");
    project.open(
        "desk.recite",
        &SCENE
            .replace("-> END", "-> cellar")
            .replace("@wait", "@wayt"),
    );
    let messages = project.harness.barrier(&fixture);
    let after = messages
        .iter()
        .rfind(|message| message["params"]["uri"] == fixture.as_str())
        .expect("the fixture is checked again when its dialogue changes");
    assert_eq!(after["params"]["diagnostics"][0]["range"], range(1, 29, 33));
    assert_eq!(after["params"]["diagnostics"][1], Value::Null);
    project.harness.finish();
}

#[test]
fn completion_offers_the_scenes_choices_by_id_and_wording() {
    let mut project = Project::start(&[]);
    project.open("tests/desk.toml", "[dialogue]\nchoices = [\"wa\n");
    let items = project.at("textDocument/completion", "tests/desk.toml", 1, 14);
    let items = items.as_array().expect("completion items");
    assert_eq!(
        items.iter().map(|item| &item["label"]).collect::<Vec<_>>(),
        ["wait", "ask_room"]
    );
    let first = &items[0];
    assert_eq!(first["detail"], "Hey, wait!");
    assert_eq!(first["documentation"], "Can I help?");
    assert_eq!(first["filterText"], "wait Hey, wait!");
    assert_eq!(
        first["textEdit"],
        json!({ "range": range(1, 12, 14), "newText": "wait" })
    );
    assert!(first["sortText"].as_str() < items[1]["sortText"].as_str());

    project.open("tests/empty.toml", "[dialogue]\nchoices = [\"\"]\n");
    let started = project.at("textDocument/completion", "tests/empty.toml", 1, 12);
    assert_eq!(started[0]["textEdit"]["range"], range(1, 12, 12));

    let outside = project.at("textDocument/completion", "tests/desk.toml", 0, 3);
    assert_eq!(outside, Value::Null);

    project.open("desk.recite", SCENE);
    let quote_in_prose = project.request(
        "textDocument/completion",
        "desk.recite",
        2,
        4,
        &json!({ "context": { "triggerKind": 2, "triggerCharacter": "\"" } }),
    );
    assert_eq!(quote_in_prose, Value::Null);
    project.harness.finish();
}

#[test]
fn hints_and_hover_say_what_an_id_stands_for() {
    let mut project = Project::start(&[]);
    project.open(
        "tests/desk.toml",
        "[dialogue]\nchoices = [\n  \"wait\",\n  \"unknown\",\n  \"light\",\n]\n",
    );
    let hints = project.request(
        "textDocument/inlayHint",
        "tests/desk.toml",
        0,
        0,
        &json!({ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 6, "character": 0 } } }),
    );
    let hints = hints
        .as_array()
        .expect("inlay hints")
        .iter()
        .map(|hint| (&hint["label"], &hint["position"]))
        .collect::<Vec<_>>();
    assert_eq!(
        hints,
        [
            (&json!("Hey, wait!"), &json!({ "line": 2, "character": 8 })),
            (
                &json!("Light a match."),
                &json!({ "line": 4, "character": 9 })
            ),
        ]
    );

    let reply = project.at("textDocument/hover", "tests/desk.toml", 2, 4);
    assert_eq!(
        reply["contents"]["value"],
        "\"Hey, wait!\", answering \"Can I help?\" in block `start` of desk.recite."
    );
    assert_eq!(reply["range"], range(2, 3, 7));
    let opening = project.at("textDocument/hover", "tests/desk.toml", 4, 4);
    assert_eq!(
        opening["contents"]["value"],
        "\"Light a match.\", in block `cellar` of elsewhere.recite."
    );
    project.harness.finish();
}

#[test]
fn definition_and_references_join_a_choice_and_the_fixtures_that_list_it() {
    let listed = "[dialogue]\nchoices = [\"wait\", \"wait\"]\n";
    let mut project = Project::start(&[("tests/saved.toml", listed)]);
    project.open("tests/open.toml", "[dialogue]\nchoices = [\"wait\"]\n");
    project.open("desk.recite", SCENE);

    let declared = json!({ "uri": project.uri("desk.recite"), "range": range(3, 4, 9) });
    assert_eq!(
        project.at("textDocument/definition", "tests/open.toml", 1, 13),
        declared
    );
    let listings = [
        json!({ "uri": project.uri("tests/open.toml"), "range": range(1, 12, 16) }),
        json!({ "uri": project.uri("tests/saved.toml"), "range": range(1, 12, 16) }),
        json!({ "uri": project.uri("tests/saved.toml"), "range": range(1, 20, 24) }),
    ];
    let mut everything = vec![declared];
    everything.extend(listings.clone());
    for (path, line, character) in [("desk.recite", 3, 6), ("tests/open.toml", 1, 13)] {
        for (include_declaration, expected) in [(true, &everything[..]), (false, &listings[..])] {
            let found = project.request(
                "textDocument/references",
                path,
                line,
                character,
                &json!({ "context": { "includeDeclaration": include_declaration } }),
            );
            assert_eq!(found, json!(expected), "{path}");
        }
    }
    project.harness.finish();
}

#[test]
fn renaming_a_choice_from_either_side_edits_the_dialogue_and_the_fixtures() {
    let listed = "[dialogue]\nchoices = [\"ask_room\", \"wait\"]\n";
    let mut project = Project::start(&[
        ("tests/saved.toml", listed),
        ("tests/other.toml", "[dialogue]\nchoices = [\"ask_room\"]\n"),
    ]);
    project.open("tests/open.toml", "[dialogue]\nchoices = [\"wait\"]\n");
    project.open("desk.recite", SCENE);

    let prepared = project.at("textDocument/prepareRename", "tests/open.toml", 1, 13);
    assert_eq!(
        prepared,
        json!({ "range": range(1, 12, 16), "placeholder": "wait" })
    );
    let edit = |project: &Project, path: &str, version: Value, range: Value, text: &str| {
        json!({
            "textDocument": { "uri": project.uri(path), "version": version },
            "edits": [{ "range": range, "newText": text }]
        })
    };
    for (path, line, character) in [("desk.recite", 3, 6), ("tests/open.toml", 1, 13)] {
        let renamed = project.request(
            "textDocument/rename",
            path,
            line,
            character,
            &json!({ "newName": "stop" }),
        );
        let edits = renamed["documentChanges"]
            .as_array()
            .expect("document changes")
            .iter()
            .filter(|change| change["edits"] != json!([]))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(
            edits,
            [
                edit(&project, "desk.recite", json!(1), range(3, 4, 9), "@stop"),
                edit(
                    &project,
                    "tests/open.toml",
                    json!(1),
                    range(1, 12, 16),
                    "stop"
                ),
                edit(
                    &project,
                    "tests/saved.toml",
                    Value::Null,
                    range(1, 24, 28),
                    "stop"
                ),
            ],
            "{path}"
        );
    }
    project.harness.finish();
}

#[test]
fn a_toml_file_is_never_read_as_dialogue() {
    let mut project = Project::start(&[]);
    for path in ["Cargo.toml", "tests/desk.toml", "recite.project.toml"] {
        let text = if path == "recite.project.toml" {
            MANIFEST
        } else {
            "[package]\nname = \"desk\"\n"
        };
        assert_eq!(project.open(path, text), json!([]), "{path}");
        let document = json!({ "textDocument": { "uri": project.uri(path) } });
        for method in ["textDocument/foldingRange", "textDocument/documentSymbol"] {
            assert_eq!(
                project.harness.request_result(method, &document),
                Value::Null,
                "{method} {path}"
            );
        }
        let formatted = project.harness.request_result(
            "textDocument/formatting",
            &json!({
                "textDocument": { "uri": project.uri(path) },
                "options": { "tabSize": 2, "insertSpaces": true }
            }),
        );
        assert_eq!(formatted, Value::Null, "{path}");
    }
    project.harness.finish();
}

#[test]
fn an_open_manifest_keeps_its_own_diagnostics() {
    let root = TempDir::new().expect("temporary project");
    let broken = "format_version = 1\n\n[discovery]\nfixtures = [\"tests/*\"]\n";
    write(root.path(), "recite.project.toml", broken);
    let mut harness = StdioHarness::start(&json!({
        "capabilities": {},
        "workspaceFolders": [{ "uri": file_uri(root.path()), "name": "desk" }]
    }));
    let manifest = file_uri(
        &root
            .path()
            .canonicalize()
            .expect("root")
            .join("recite.project.toml"),
    );
    let reported = harness.diagnostics(&manifest)["diagnostics"].clone();
    assert_ne!(reported, json!([]));
    harness.did_open(&manifest, 1, broken);
    assert_eq!(harness.diagnostics(&manifest)["diagnostics"], reported);
    harness.finish();
}

#[test]
fn renaming_a_block_edits_the_manifest_and_the_fixtures_that_name_it() {
    let keyed = "[choices]\nstart = \"wait\"\n";
    let mut project = Project::start(&[
        ("tests/saved.toml", keyed),
        ("tests/other.toml", "[dialogue]\nchoices = [\"wait\"]\n"),
    ]);
    project.open("tests/open.toml", &format!("# Unsaved.\n{keyed}"));
    project.open("desk.recite", SCENE);
    let rename = |project: &mut Project| {
        project.request(
            "textDocument/rename",
            "desk.recite",
            0,
            4,
            &json!({ "newName": "arrival" }),
        )
    };
    let edits_to = |renamed: &Value, uri: &str| {
        renamed["documentChanges"]
            .as_array()
            .expect("document changes")
            .iter()
            .find(|change| change["textDocument"]["uri"] == uri)
            .map(|change| {
                (
                    change["textDocument"]["version"].clone(),
                    change["edits"].clone(),
                )
            })
    };
    let edit = |range: Value, text: &str| json!([{ "range": range, "newText": text }]);

    let renamed = rename(&mut project);
    for (path, version, expected) in [
        (
            "recite.project.toml",
            Value::Null,
            edit(range(8, 8, 15), "\"arrival\""),
        ),
        (
            "tests/saved.toml",
            Value::Null,
            edit(range(1, 0, 5), "arrival"),
        ),
        ("tests/open.toml", json!(1), edit(range(2, 0, 5), "arrival")),
    ] {
        assert_eq!(
            edits_to(&renamed, &project.uri(path)),
            Some((version, expected)),
            "{path}"
        );
    }
    assert_eq!(edits_to(&renamed, &project.uri("tests/other.toml")), None);

    project.open("recite.project.toml", &format!("# Unsaved.\n{MANIFEST}"));
    let renamed = rename(&mut project);
    assert_eq!(
        edits_to(&renamed, &project.uri("recite.project.toml")),
        Some((json!(1), edit(range(9, 8, 15), "\"arrival\"")))
    );
    project.harness.finish();
}

#[test]
fn a_block_rename_that_would_break_a_project_file_says_which() {
    for (fixture, elsewhere, reason) in [
        (
            "",
            ":: start speaker=mara\n-> END\n",
            "which one is used in recite.project.toml",
        ),
        (
            "[choices]\nstart = \"wait\"\narrival = \"wait\"\n",
            ELSEWHERE,
            "to `arrival`: tests/desk.toml already lists a choice",
        ),
    ] {
        let mut project = Project::start(&[("tests/desk.toml", fixture)]);
        project.open("desk.recite", SCENE);
        project.open("elsewhere.recite", elsewhere);
        let params = json!({
            "textDocument": { "uri": project.uri("desk.recite") },
            "position": { "line": 0, "character": 4 },
            "newName": "arrival"
        });
        let id = project.harness.request("textDocument/rename", &params);
        let refused = project.harness.response_message(id);
        let message = refused["error"]["message"].as_str().expect("a refusal");
        assert!(message.contains(reason), "{message}");
        project.harness.finish();
    }
}
