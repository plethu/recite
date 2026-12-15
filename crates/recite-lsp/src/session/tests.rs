//! The session against the playground project, opened from memory at a root that isn't on disk,
//! as a browser opens it.
use serde_json::{Value, json};

use super::*;

const SCENE: &str = include_str!("../../../../fixtures/playground/shoulders/shoulders.recite");
const SCHEMA: &str = include_str!("../../../../fixtures/playground/shoulders/schema.toml");
const ROOT: &str = "file:///playground-not-on-disk/";
const SCENE_URI: &str = "file:///playground-not-on-disk/shoulders.recite";
const SCHEMA_URI: &str = "file:///playground-not-on-disk/schema.toml";

struct Client {
    session: Session,
    next_id: i32,
}

impl Client {
    fn new() -> Self {
        let catalog = UiCatalog::load_default().unwrap_or_else(|error| panic!("{error}"));
        Self {
            session: Session::new(catalog),
            next_id: 0,
        }
    }

    fn send(&mut self, message: &Value) -> Vec<Value> {
        self.session
            .handle(&message.to_string())
            .unwrap_or_else(|error| panic!("{error}"))
            .iter()
            .map(|reply| serde_json::from_str(reply).unwrap_or_else(|error| panic!("{error}")))
            .collect()
    }

    fn request(&mut self, method: &str, params: &Value) -> (Value, Vec<Value>) {
        self.next_id += 1;
        let id = self.next_id;
        let mut replies =
            self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let index = replies
            .iter()
            .position(|reply| reply["id"] == json!(id))
            .unwrap_or_else(|| panic!("{method} has no response: {replies:?}"));
        (replies.remove(index), replies)
    }

    fn notify(&mut self, method: &str, params: &Value) -> Vec<Value> {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    fn open_project(&mut self) -> Vec<Value> {
        let (response, _) = self.request(
            "initialize",
            &json!({"capabilities": {}, "rootUri": ROOT, "initializationOptions": {"schema": "schema.toml"}}),
        );
        assert!(response["result"]["capabilities"]["completionProvider"].is_object());
        self.notify("initialized", &json!({}));
        let mut published = self.open(SCHEMA_URI, "toml", SCHEMA);
        published.extend(self.open(SCENE_URI, "recite", SCENE));
        published
    }

    fn open(&mut self, uri: &str, language: &str, text: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didOpen",
            &json!({"textDocument": {"uri": uri, "languageId": language, "version": 1, "text": text}}),
        )
    }
}

/// The diagnostic codes last published for `uri`.
fn codes(published: &[Value], uri: &str) -> Option<Vec<String>> {
    published
        .iter()
        .rev()
        .find(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
        })
        .map(|message| {
            message["params"]["diagnostics"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|diagnostic| diagnostic["code"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
}

#[test]
fn the_playground_project_checks_clean_without_a_disk() {
    let mut client = Client::new();
    let published = client.open_project();
    assert_eq!(
        codes(&published, SCENE_URI),
        Some(Vec::new()),
        "{published:#?}"
    );
    assert!(
        published
            .iter()
            .flat_map(|message| message["params"]["diagnostics"]
                .as_array()
                .into_iter()
                .flatten())
            .all(|diagnostic| diagnostic["code"] != "RECITE_SCHEMA_IO"),
        "a missing disk copy of the open schema must not surface: {published:#?}"
    );
}

#[test]
fn removing_an_effect_from_the_schema_flags_the_scene() {
    let mut client = Client::new();
    client.open_project();
    let edited = SCHEMA.replace("[effects.play_sfx]", "[effects.play_sound]");
    let published = client.notify(
        "textDocument/didChange",
        &json!({"textDocument": {"uri": SCHEMA_URI, "version": 2}, "contentChanges": [{"text": edited}]}),
    );
    assert_eq!(
        codes(&published, SCENE_URI),
        Some(vec!["RECITE_VALIDATE017".to_owned(); 2]),
        "each of the scene's two sound effects is flagged: {published:#?}"
    );
}

#[test]
fn queries_answer_from_the_open_files() {
    let mut client = Client::new();
    client.open_project();
    let (symbols, _) = client.request(
        "textDocument/documentSymbol",
        &json!({"textDocument": {"uri": SCENE_URI}}),
    );
    let blocks: Vec<&str> = symbols["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|symbol| symbol["name"].as_str())
        .collect();
    assert_eq!(blocks, ["desk", "bed", "kettle", "kiss"], "{symbols:#}");

    let (line, character) = SCENE
        .lines()
        .enumerate()
        .find_map(|(index, line)| Some((index, line.find("play_sfx")? + 1)))
        .unwrap_or_else(|| panic!("the scene plays a sound"));
    let (hover, _) = client.request(
        "textDocument/hover",
        &json!({"textDocument": {"uri": SCENE_URI}, "position": {"line": line, "character": character}}),
    );
    // The schema declares the sound as immediate; without it there is nothing to say.
    assert_eq!(
        hover["result"]["contents"]["value"], "effect request -> immediate",
        "{hover:#}"
    );
}

#[test]
fn requests_before_initialize_and_after_shutdown_fail() {
    let mut client = Client::new();
    let (early, _) = client.request("textDocument/hover", &json!({}));
    assert_eq!(
        early["error"]["code"],
        json!(ErrorCode::ServerNotInitialized as i32)
    );
    client.open_project();
    let (shutdown, _) = client.request("shutdown", &Value::Null);
    assert_eq!(shutdown["result"], Value::Null);
    let (late, _) = client.request("textDocument/hover", &json!({}));
    assert_eq!(
        late["error"]["code"],
        json!(ErrorCode::InvalidRequest as i32)
    );
}
