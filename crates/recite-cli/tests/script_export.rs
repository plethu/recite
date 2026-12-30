#![cfg(test)]
//! `recite export --to script` and `recite stats`: a project's dialogue as a script to read,
//! and its word counts.

use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[project]\n",
    "schema = \"schema.json\"\n\n",
    "[discovery]\n",
    "catalogs = [\"locales/*.po\"]\n\n",
    "[recording]\n",
    "direction = [\"tone\"]\n\n",
    "[[scenes]]\n",
    "id = \"bounty\"\n",
    "title = \"The bounty\"\n",
    "asset = \"build/dialogue.recitec\"\n",
    "block = \"desk\"\n",
    "participants = [\"captain\"]\n\n",
    "[[scenes]]\n",
    "id = \"market\"\n",
    "asset = \"build/dialogue.recitec\"\n",
    "block = \"market\"\n",
    "participants = [\"orla\"]\n",
);

const SCHEMA: &str = r#"{
  "schema_version": 1,
  "types": {"stage": {"kind": "enum", "values": ["open", "done"]}},
  "registries": {"item": {"values": ["shield", "mirror"]}},
  "speakers": {"captain": {"display_name": "Captain Hale"}, "orla": {}},
  "conditions": {
    "stage": {"params": [], "returns": "enum:stage"},
    "has_item": {"params": [{"name": "item", "type": "registry:item"}]},
    "wanted": {"params": []}
  },
  "effects": {
    "start_quest": {"modes": ["blocking"], "params": []}
  },
  "metadata": {
    "tone": {"targets": ["line"], "type": "string"}
  }
}"#;

const SOURCE: &str = concat!(
    ":: desk default speaker=captain\n",
    "> tone=\"gruff\" @intro\n",
    "  The mill road's shut.\n",
    "> @intro_more\n",
    "  Something with scales moved in.\n",
    ":match stage()\n",
    "  :case open\n",
    "    ? @accept\n",
    "      I'll go.\n",
    "      -> armoury\n",
    "    ? requires=(not wanted()) @later\n",
    "      Later.\n",
    "      -> END\n",
    "  :case _\n",
    "    > speaker=orla @closed\n",
    "      Nothing doing.\n",
    "    -> END\n",
    "\n",
    ":: armoury speaker=captain\n",
    ":if has_item(shield) or has_item(mirror)\n",
    "  > @ready\n",
    "    Good, a shield.\n",
    ":else\n",
    "  > @warn\n",
    "    Buy a mirror shield before you go.\n",
    "! blocking start_quest()\n",
    "-> END\n",
    "\n",
    ":: market\n",
    "> @stalls\n",
    "  Rain on the awnings.\n",
    "-> END\n",
);

const CATALOG: &str = concat!(
    "msgid \"\"\n",
    "msgstr \"\"\n",
    "\"Language: fr\\n\"\n",
    "\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
    "msgctxt \"intro\"\n",
    "msgid \"The mill road's shut.\"\n",
    "msgstr \"La route du moulin est fermée.\"\n\n",
    "msgctxt \"accept\"\n",
    "msgid \"I'll go.\"\n",
    "msgstr \"J'y vais.\"\n",
);

fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    write_project_manifest(root, MANIFEST);
    write_file(root, "schema.json", SCHEMA);
    write_recite(root, "main.recite", SOURCE);
    write_file(root, "locales/fr.po", CATALOG);
    temp
}

fn export(root: &Path, args: &[&str]) -> String {
    let output = recite()
        .args(["export", "--to", "script"])
        .args(args)
        .arg(root)
        .assert_success();
    stdout(&output)
}

#[test]
fn markdown_lists_each_block_with_speakers_cues_choices_and_ids() {
    let temp = project();
    assert_eq!(
        export(temp.path(), &["--scene", "bounty"]),
        concat!(
            "# The bounty\n",
            "\n",
            "## desk\n",
            "\n",
            "`main.recite:1`\n",
            "\n",
            "**CAPTAIN HALE** *(gruff)*\\\n",
            "The mill road's shut. `intro`\n",
            "\n",
            "Something with scales moved in. `intro_more`\n",
            "\n",
            "*If stage() is open*\n",
            "\n",
            "> 1. I'll go. → [armoury](#armoury) `accept`\n",
            ">\n",
            "> 2. Later. *(needs not wanted())* → End `later`\n",
            "\n",
            "*If stage() is anything else*\n",
            "\n",
            "> **ORLA**\\\n",
            "> Nothing doing. `closed`\n",
            ">\n",
            "> → End\n",
            "\n",
            "## armoury\n",
            "\n",
            "`main.recite:19`\n",
            "\n",
            "*If has\\_item(shield) or has\\_item(mirror)*\n",
            "\n",
            "> **CAPTAIN HALE**\\\n",
            "> Good, a shield. `ready`\n",
            "\n",
            "*Otherwise*\n",
            "\n",
            "> **CAPTAIN HALE**\\\n",
            "> Buy a mirror shield before you go. `warn`\n",
            "\n",
            "*blocking effect start\\_quest()*\n",
            "\n",
            "→ End\n",
        )
    );
}

#[test]
fn a_translation_stands_in_for_the_source_and_the_rest_are_marked() {
    let temp = project();
    let script = export(temp.path(), &["--locale", "fr", "--block", "desk"]);

    assert!(script.contains("\nLanguage: fr\n"), "{script}");
    assert!(
        script.contains("La route du moulin est fermée. `intro`"),
        "{script}"
    );
    assert!(
        script.contains("Something with scales moved in. *(untranslated)* `intro_more`"),
        "{script}"
    );
    assert!(
        script.contains("2. Later. *(untranslated)* *(needs not wanted())* → End `later`"),
        "{script}"
    );
    // `armoury` is left out, so its name has nothing to link to.
    assert!(!script.contains("## armoury"), "{script}");
    assert!(
        script.contains("1. J'y vais. → armoury `accept`"),
        "{script}"
    );
}

#[test]
fn html_is_written_where_the_output_says_and_links_each_choice_to_its_block() {
    let temp = project();
    let output = temp.path().join("out/script.html");
    let result = recite()
        .args(["export", "--to", "script", "--scene", "bounty", "-o"])
        .arg(&output)
        .arg(temp.path())
        .assert_success();

    assert!(stderr(&result).starts_with("wrote "), "{}", stderr(&result));
    let html = std::fs::read_to_string(&output).expect("html written");
    assert!(html.starts_with("<!DOCTYPE html>\n<html>\n"), "{html}");
    assert!(html.contains("<h2 id=\"desk\">desk</h2>"), "{html}");
    assert!(
        html.contains(
            "<p class=\"speaker\">Captain Hale <span class=\"direction\">(gruff)</span></p>"
        ),
        "{html}"
    );
    assert!(
        html.contains("<a class=\"target\" href=\"#armoury\">→\u{a0}armoury</a>"),
        "{html}"
    );
    assert!(html.contains("needs not wanted()"), "{html}");
}

#[test]
fn html_declares_each_language_where_it_changes() {
    let temp = project();
    write_project_manifest(
        temp.path(),
        &format!("{MANIFEST}\n[prose]\nlanguage = \"en-GB\"\n"),
    );
    let output = temp.path().join("fr.html");
    recite()
        .args([
            "export", "--to", "script", "--locale", "fr", "--block", "desk", "-o",
        ])
        .arg(&output)
        .arg(temp.path())
        .assert_success();

    let html = std::fs::read_to_string(&output).expect("html written");
    assert!(html.contains("<html lang=\"fr\">"), "{html}");
    assert!(
        html.contains("<p class=\"text\" dir=\"auto\">La route du moulin est fermée.</p>"),
        "{html}"
    );
    assert!(
        html.contains(
            "<p class=\"text\" dir=\"auto\" lang=\"en-GB\">Something with scales moved in."
        ),
        "{html}"
    );
    assert!(
        html.contains("<p class=\"cue\" lang=\"en-US\">If stage() is open</p>"),
        "{html}"
    );
}

#[test]
fn a_gettext_locale_is_declared_as_a_language_tag() {
    let temp = project();
    write_file(
        temp.path(),
        "locales/pt.po",
        &CATALOG.replace("Language: fr", "Language: pt_BR"),
    );
    let output = temp.path().join("pt.html");
    recite()
        .args(["export", "--to", "script", "--locale", "pt_BR", "-o"])
        .arg(&output)
        .arg(temp.path())
        .assert_success();

    let html = std::fs::read_to_string(&output).expect("html written");
    assert!(html.contains("<html lang=\"pt-BR\">"), "{html}");
}

#[test]
fn markdown_links_a_heading_by_its_anchor_and_escapes_what_would_start_a_list() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "format_version = 1\n");
    write_recite(
        temp.path(),
        "main.recite",
        concat!(
            ":: Town.Square default\n",
            "? @go\n",
            "  1. Go round.\n",
            "  -> Town.Square\n",
        ),
    );
    let script = export(temp.path(), &[]);

    assert!(script.contains("## Town.Square\n"), "{script}");
    assert!(
        script.contains("1. 1\\. Go round. → [Town.Square](#townsquare) `go`"),
        "{script}"
    );
}

#[test]
fn refuses_an_unknown_block_scene_or_output_kind() {
    let temp = project();
    let refused = |args: &[&str]| {
        let mut command = recite();
        command.args(args).arg(temp.path());
        let output = run(&mut command);
        output.assert_failure();
        stderr(&output)
    };

    let block = refused(&["export", "--to", "script", "--block", "cellar"]);
    assert!(block.contains("the project has no block cellar"), "{block}");
    let scene = refused(&["stats", "--scene", "cellar"]);
    assert!(
        scene.contains("has no scene cellar; its scenes are bounty, market"),
        "{scene}"
    );
    let kind = refused(&["export", "--to", "script", "-o", "script.pdf"]);
    assert!(
        kind.contains("can't tell what to write from script.pdf"),
        "{kind}"
    );
    assert!(!Path::new("script.pdf").exists());
}

#[test]
fn stats_count_words_per_speaker_and_the_longest_stretches() {
    let temp = project();
    let output = recite()
        .args(["stats", "--pace", "60"])
        .arg(temp.path())
        .assert_success();

    let name = temp
        .path()
        .file_name()
        .expect("folder name")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        stdout(&output),
        format!(
            concat!(
                "{name}\n",
                "28 words in 8 lines and choices, about 28 s read aloud at 60 words a minute\n",
                "\n",
                "Speakers\n",
                "  Captain Hale: 19 words in 4 lines, about 19 s\n",
                "  no speaker: 4 words in 1 line, about 4 s\n",
                "  orla: 2 words in 1 line, about 2 s\n",
                "  player choices: 3 words in 2 choices\n",
                "\n",
                "Longest stretches without a choice\n",
                "  intro to closed, from desk: 3 lines, 11 words, about 11 s\n",
                "  warn to warn, from armoury: 1 line, 7 words, about 7 s\n",
                "  stalls to stalls, from market: 1 line, 4 words, about 4 s\n",
            ),
            name = name
        )
    );
}

#[test]
fn stats_as_json_give_counts_and_seconds() {
    let temp = project();
    let output = recite()
        .args(["stats", "--scene", "market", "--format", "json"])
        .arg(temp.path())
        .assert_success();

    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("json");
    assert_eq!(json["format_version"], 1);
    assert_eq!(json["words_per_minute"], 183);
    assert_eq!(json["total"]["words"], 4);
    assert_eq!(json["total"]["seconds"], 2);
    assert_eq!(json["speakers"][0]["id"], serde_json::Value::Null);
    assert_eq!(json["stretches"][0]["first"], "stalls");
}

#[test]
fn structured_script_returns_the_markdown_inside_the_report() {
    let temp = project();
    let output = run(recite()
        .args([
            "export",
            "--to",
            "script",
            "--format",
            "structured",
            "--block",
            "desk",
        ])
        .arg(temp.path()));
    output.assert_success().assert_stderr("");
    let records = records(&output);
    assert_eq!(records.len(), 2);
    let data = &records[1]["data"];
    assert_eq!(data["target"], "script");
    assert_eq!(data["outcome"], "rendered");
    assert_eq!(data["markdown"], export(temp.path(), &["--block", "desk"]));
}
