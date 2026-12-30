//! Trigger characters open completion only where they start a name.

use std::time::Duration;

use lsp_types::request::Completion;
use lsp_types::{
    CompletionContext, CompletionItem, CompletionParams, CompletionResponse, CompletionTriggerKind,
    PartialResultParams, Position, TextDocumentIdentifier, TextDocumentPositionParams, Uri,
    WorkDoneProgressParams,
};
use tempfile::TempDir;

use super::support::{Harness, file_uri, harness_for_root, write_file};

const INN: &str = concat!(
    ":: start default\n",
    "> @greet\n",
    "  Mind the step: it's steep.\n",
    "-> \n",
    "-> other.recite::\n",
    ":: cellar\n",
    "-> END\n",
);

fn typed(
    harness: &mut Harness,
    uri: &Uri,
    line: u32,
    character: u32,
    trigger: &str,
) -> Vec<String> {
    offered(harness, uri, line, character, trigger)
        .into_iter()
        .map(|item| item.label)
        .collect()
}

fn offered(
    harness: &mut Harness,
    uri: &Uri,
    line: u32,
    character: u32,
    trigger: &str,
) -> Vec<CompletionItem> {
    let response = harness.request::<Completion>(CompletionParams {
        text_document_position: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(line, character),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
        context: Some(CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
            trigger_character: Some(trigger.to_owned()),
        }),
    });
    match response {
        Some(CompletionResponse::Array(items)) => items,
        Some(CompletionResponse::List(list)) => list.items,
        None => Vec::new(),
    }
}

pub(super) fn colons_and_arrows_complete_targets_but_not_punctuation() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(temp.path(), "recite.project.toml", "format_version = 1\n");
    write_file(temp.path(), "inn.recite", INN);
    write_file(temp.path(), "other.recite", ":: hall\n-> END\n");
    let mut harness = harness_for_root(temp.path());
    let inn = file_uri(&temp.path().join("inn.recite"));
    harness.did_open(inn.clone(), 1, INN);
    while harness
        .recv_publish_diagnostics_within(Duration::from_secs(120))
        .uri
        != inn
    {}

    // A colon in prose and the `>` that starts a line are punctuation.
    assert_eq!(typed(&mut harness, &inn, 2, 16, ":"), Vec::<String>::new());
    assert_eq!(typed(&mut harness, &inn, 1, 1, ">"), Vec::<String>::new());
    // `->` and `file.recite::` start block targets.
    let arrow = typed(&mut harness, &inn, 3, 2, ">");
    assert!(arrow.contains(&"cellar".to_owned()), "{arrow:?}");
    assert_eq!(typed(&mut harness, &inn, 4, 17, ":"), ["hall"]);
    harness.finish();
}

const LETTERS: &str = concat!(
    ":: start default\n",
    "> speaker=rhea plural=letters_remaining @letters_left\n",
    "  You have one letter left, {\n",
    "  | You have {letters_remaining} letters left, {\n",
    "> @escaped\n",
    "  Braces like \\{\n",
    "? plural= @ask\n",
    "  Ask {\n",
    "  -> {\n",
    "> bind=(name:string=$player_name) @bound\n",
    "  Morning, {\n",
    "> plural=toll @tolled\n",
    "  One coin.\n",
    "  | Several coins.\n",
    "> plural=toll @price\n",
    "  A single form.\n",
    "> plural=\n",
);

pub(super) fn inputs_complete_and_hover_in_placeholders_and_plural_counts() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n[project]\nschema = \"schema.json\"\n",
    );
    write_file(
        temp.path(),
        "schema.json",
        include_str!("../../../../fixtures/schema/valid/inputs_manifest.json"),
    );
    write_file(temp.path(), "letters.recite", LETTERS);
    let mut harness = harness_for_root(temp.path());
    let letters = file_uri(&temp.path().join("letters.recite"));
    harness.did_open(letters.clone(), 1, LETTERS);
    while harness
        .recv_publish_diagnostics_within(Duration::from_secs(120))
        .uri
        != letters
    {}

    // A placeholder can show any input.
    let shown = offered(&mut harness, &letters, 2, 29, "{");
    let labels = shown
        .iter()
        .map(|item| item.label.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        ["has_met", "letters_remaining", "toll", "traveller_name"]
    );
    let toll = shown.iter().find(|item| item.label == "toll");
    assert_eq!(
        toll.and_then(|item| item.detail.as_deref()),
        Some("input -> float")
    );
    // A plural line's form is picked by a whole number.
    assert_eq!(
        typed(&mut harness, &letters, 1, 22, "="),
        ["letters_remaining"]
    );
    let every_input = ["has_met", "letters_remaining", "toll", "traveller_name"];
    assert_eq!(typed(&mut harness, &letters, 3, 48, "{"), every_input);
    assert_eq!(typed(&mut harness, &letters, 7, 7, "{"), every_input);
    // An escaped brace is prose, a choice has no plural form, and a brace on a divert line is
    // punctuation.
    let nothing = Vec::<String>::new();
    assert_eq!(typed(&mut harness, &letters, 5, 16, "{"), nothing);
    assert_eq!(typed(&mut harness, &letters, 6, 9, "="), nothing);
    assert_eq!(typed(&mut harness, &letters, 8, 6, "{"), nothing);
    // A `bind=` line names its own placeholders.
    assert_eq!(typed(&mut harness, &letters, 10, 12, "{"), nothing);
    // Hovering an input, in a placeholder or as a plural count, shows its type.
    for position in [Position::new(3, 16), Position::new(1, 25)] {
        let hover = harness.hover(letters.clone(), position);
        let shown = serde_json::to_string(&hover).unwrap_or_default();
        assert!(
            shown.contains("input `letters_remaining` -> int"),
            "{position:?}: {shown}"
        );
    }
    // A plural count that is not a whole number still hovers, so the author can see why it fails.
    let hover = harness.hover(letters.clone(), Position::new(11, 11));
    let shown = serde_json::to_string(&hover).unwrap_or_default();
    assert!(shown.contains("input `toll` -> float"), "{shown}");
    // The same field on a single-form line is game metadata.
    assert_eq!(typed(&mut harness, &letters, 14, 9, "="), nothing);
    let hover = harness.hover(letters.clone(), Position::new(14, 11));
    let shown = serde_json::to_string(&hover).unwrap_or_default();
    assert!(!shown.contains("input `toll`"), "{shown}");
    assert_eq!(
        typed(&mut harness, &letters, 16, 9, "="),
        ["letters_remaining"]
    );
    harness.finish();
}

const CALLS: &str = concat!(
    ":: start default\n",
    "? requires=(trust_gte(hazel, \n",
    "? requires=(trust_gte(threshold=3, \n",
    "! deferred advance_thread(thread_id=\n",
    ":if (\n",
    "! deferred advance_thread(thread_id=hazel_intro, stage=fresh)\n",
    ":if !trust_gte(hazel, 3, )&&(trust_gte(hazel, ))\n",
    "? requires=(ready()||!trust_gte(threshold=3, )) @rthh7ab\n",
);

fn calls_project(schema: &str) -> (TempDir, Harness, Uri, Vec<lsp_types::Diagnostic>) {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n[project]\nschema = \"schema.json\"\n",
    );
    write_file(temp.path(), "schema.json", schema);
    write_file(temp.path(), "calls.recite", CALLS);
    let harness = harness_for_root(temp.path());
    let calls = file_uri(&temp.path().join("calls.recite"));
    harness.did_open(calls.clone(), 1, CALLS);
    loop {
        let published = harness.recv_publish_diagnostics_within(Duration::from_secs(120));
        if published.uri == calls {
            return (temp, harness, calls, published.diagnostics);
        }
    }
}

pub(super) fn argument_names_complete_inside_a_call() {
    let (_temp, mut harness, calls, _) = calls_project(include_str!(
        "../../../../fixtures/schema/valid/generated_manifest.json"
    ));

    let after_position = offered(&mut harness, &calls, 1, 22, "(");
    assert_eq!(
        after_position
            .iter()
            .map(|item| (item.label.as_str(), item.insert_text.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("actor_a", Some("actor_a=")),
            ("actor_b", Some("actor_b=")),
            ("threshold", Some("threshold=")),
        ]
    );
    assert_eq!(after_position[0].detail.as_deref(), Some("speaker"));
    assert_eq!(
        typed(&mut harness, &calls, 1, 29, ","),
        ["actor_b", "threshold"]
    );
    assert_eq!(
        typed(&mut harness, &calls, 2, 35, ","),
        ["actor_a", "actor_b"]
    );
    assert_eq!(
        typed(&mut harness, &calls, 3, 36, "="),
        Vec::<String>::new()
    );
    // Replacing a name that already has its `=` adds no second one.
    let renamed = offered(&mut harness, &calls, 5, 26, "(");
    assert_eq!(
        renamed
            .iter()
            .map(|item| (item.label.as_str(), item.insert_text.as_deref()))
            .collect::<Vec<_>>(),
        [("thread_id", None)]
    );
    // A grouping parenthesis still starts a condition.
    assert!(typed(&mut harness, &calls, 4, 5, "(").contains(&"trust_gte".to_owned()));
    assert!(typed(&mut harness, &calls, 6, 29, "(").contains(&"trust_gte".to_owned()));
    assert_eq!(
        typed(&mut harness, &calls, 6, 45, ","),
        ["actor_b", "threshold"]
    );
    assert_eq!(
        typed(&mut harness, &calls, 7, 44, ","),
        ["actor_a", "actor_b"]
    );
    harness.finish();
}

pub(super) fn a_broken_schema_does_not_report_named_arguments() {
    let (_temp, harness, _, diagnostics) = calls_project("{");
    assert_ne!(diagnostics, []);
    assert!(
        diagnostics.iter().all(|diagnostic| diagnostic.code
            != Some(lsp_types::NumberOrString::String(
                "RECITE_VALIDATE059".to_owned()
            ))),
        "{diagnostics:?}"
    );
    harness.finish();
}

pub(super) fn tags_complete_in_every_script() {
    #[derive(serde::Deserialize)]
    struct Shared {
        tags: Vec<String>,
    }
    let shared = include_str!("../../../../fixtures/editor-parity/names.json");
    let Shared { mut tags } =
        serde_json::from_str(shared).unwrap_or_else(|error| panic!("shared names: {error}"));
    tags.sort();
    let mut markup = tags
        .iter()
        .map(|tag| {
            let definition = serde_json::json!({"requires_closing": true, "translatable": true});
            (tag.clone(), definition)
        })
        .collect::<serde_json::Map<_, _>>();
    let pause = serde_json::json!({"requires_closing": false, "translatable": false});
    markup.insert("pause".to_owned(), pause);
    let mut every_tag = tags.clone();
    every_tag.push("pause".to_owned());
    every_tag.sort();

    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n[project]\nschema = \"schema.json\"\n",
    );
    let schema = serde_json::json!({"schema_version": 1, "markup": markup});
    write_file(temp.path(), "schema.json", &schema.to_string());
    let source = ":: start default\n> @a\n  Wait [\n  Wait [/\n  Wait \\[\n  and/\n";
    write_file(temp.path(), "tags.recite", source);
    let mut harness = harness_for_root(temp.path());
    let uri = file_uri(&temp.path().join("tags.recite"));
    harness.did_open(uri.clone(), 1, source);
    while harness
        .recv_publish_diagnostics_within(Duration::from_secs(120))
        .uri
        != uri
    {}

    assert_eq!(typed(&mut harness, &uri, 2, 8, "["), every_tag);
    // Only a tag that needs closing has a closing form.
    assert_eq!(typed(&mut harness, &uri, 3, 9, "/"), tags);
    let nothing = Vec::<String>::new();
    assert_eq!(typed(&mut harness, &uri, 4, 9, "["), nothing);
    assert_eq!(typed(&mut harness, &uri, 5, 6, "/"), nothing);
}
