use std::collections::BTreeSet;

use crate::Scope;

type Case = (&'static str, &'static [&'static str]);

const WIDE_DENSE: &[&str] = &["wide", "dense"];
const DECLARATIONS_100_1000: &[&str] = &["declarations_100", "declarations_1000"];
const FILES_40_400: &[&str] = &["files_40", "files_400"];
const BEATS_100_1000: &[&str] = &["beats_100", "beats_1000"];
const BLOCKS_100_1000: &[&str] = &["blocks_100", "blocks_1000"];
const SCROLLBACK_SHORT_LONG: &[&str] = &["scrollback_short", "scrollback_long"];

const PR: &[Case] = &workflows(&["small", "realistic"]);
const FULL: &[Case] = &workflows(&["small", "realistic", "medium"]);

const fn workflows(fixtures: &'static [&'static str]) -> [Case; 11] {
    [
        ("compile", fixtures),
        ("encode", fixtures),
        ("decode", fixtures),
        ("next_line", fixtures),
        ("localised_next", fixtures),
        ("choose", fixtures),
        ("traverse", fixtures),
        ("preview_recovery", fixtures),
        ("adapter_choice", &["sources_400"]),
        ("scrollback_append", SCROLLBACK_SHORT_LONG),
        ("scrollback_recent", SCROLLBACK_SHORT_LONG),
    ]
}

const WRITER: &[Case] = &[
    ("preview_start", &["passages_1000", "passages_10000"]),
    ("cold_script", &["effects_1000", "effects_10000"]),
    ("changed_draft", WIDE_DENSE),
    ("accepted_draft", WIDE_DENSE),
    ("completion_replacement", WIDE_DENSE),
];

const BOUND_TEXT: &[Case] = &[("prompt", &["authored_64", "plural_64"])];

const AUTHORING: &[Case] = &[
    ("json_schema", DECLARATIONS_100_1000),
    ("toml_schema", DECLARATIONS_100_1000),
    ("schema_workspace_fork", DECLARATIONS_100_1000),
    ("lsp_schema_actions", DECLARATIONS_100_1000),
    ("lsp_change_saved_schema", DECLARATIONS_100_1000),
    ("lsp_change_open_schema", DECLARATIONS_100_1000),
    ("lsp_completion", WIDE_DENSE),
    ("lsp_definition", WIDE_DENSE),
    ("lsp_references", WIDE_DENSE),
    ("lsp_document_symbols", WIDE_DENSE),
    ("lsp_workspace_symbols", WIDE_DENSE),
    ("lsp_publication", WIDE_DENSE),
    ("catalog_import", &["cold_100", "populated_10000"]),
    ("lsp_change", FILES_40_400),
    ("project_build", FILES_40_400),
    ("project_import", &["single_scene", "multi_scene"]),
    ("catalog_coverage", &["entries_100", "entries_1000"]),
    ("ui_labels", &["static_1000", "parameters_1000"]),
    ("format_document", BEATS_100_1000),
    ("editor_presentation", BEATS_100_1000),
    ("fixture_run", &["visits_100", "visits_1000"]),
    (
        "dialogue_change_report",
        &["scenes_10", "scenes_100", "unchanged_100", "long_blocks_10"],
    ),
    ("dialogue_script", BLOCKS_100_1000),
    ("untranslated_text", BLOCKS_100_1000),
    ("fixture_choices", &["scenes_100", "scenes_300"]),
    (
        "scene_reach",
        &[
            "topics_10",
            "topics_100",
            "optional_250",
            "scenes_10",
            "scenes_100",
        ],
    ),
    ("session_reload", FILES_40_400),
    (
        "lsp_watched_files",
        &[
            "dialogue_40",
            "dialogue_400",
            "unrelated_40",
            "unrelated_400",
        ],
    ),
];

const PROSE: &[Case] = &[
    ("prose_clean", &["clean_50"]),
    ("prose_files", &["files_4"]),
    ("prose_edit", &["lines_200", "lines_1200"]),
];

pub(super) fn expected(scope: Scope) -> BTreeSet<String> {
    workload_keys(scope).collect()
}

fn workload_keys(scope: Scope) -> impl Iterator<Item = String> {
    let cases = match scope {
        Scope::Pr => PR,
        Scope::Full => FULL,
        Scope::Writer => WRITER,
        Scope::BoundText => BOUND_TEXT,
        Scope::Authoring => AUTHORING,
        Scope::Prose => PROSE,
    };
    cases.iter().flat_map(|(function, shapes)| {
        shapes
            .iter()
            .map(move |shape| format!("{function}/{shape}"))
    })
}

#[cfg(test)]
mod tests;
