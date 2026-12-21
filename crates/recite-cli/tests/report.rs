#![cfg(test)]
//! `recite report`: what a change does to the dialogue since a git revision.

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use crate::support;
use support::*;

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[discovery]\n",
    "fixtures = [\"tests/*.toml\"]\n",
    "catalogs = [\"locales/*.po\"]\n\n",
    "[[scenes]]\n",
    "id = \"harbour\"\n",
    "asset = \"build/dialogue.recitec\"\n",
    "block = \"start\"\n",
    "participants = [\"narrator\"]\n",
);

const BASE: &str = concat!(
    ":: start default speaker=narrator\n",
    "> @arrive\n",
    "  The ferry docks.\n",
    "> @ask\n",
    "  Where to?\n",
    "  ? @town\n",
    "    Into town.\n",
    "    -> town\n",
    "  ? @stay\n",
    "    Stay aboard.\n",
    "    -> END\n",
    "\n",
    ":: town\n",
    "> @square\n",
    "  The square is quiet.\n",
    "-> END\n",
);

/// The fixture always goes into town, where it is dry, so it never reaches the harbour or the rain.
const FIXTURE: &str = "[dialogue]\nchoices = [\"town\"]\n\n[conditions]\n\"raining()\" = false\n";

const CATALOG: &str = concat!(
    "msgid \"\"\n",
    "msgstr \"\"\n",
    "\"Language: fr\\n\"\n",
    "\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
    "msgctxt \"arrive\"\n",
    "msgid \"The ferry docks.\"\n",
    "msgstr \"Le bac accoste.\"\n\n",
    "msgctxt \"square\"\n",
    "msgid \"The square is quiet.\"\n",
    "msgstr \"La place est calme.\"\n",
);

/// `arrive` is reworded, the `stay` choice gives way to a new `harbour` choice and block, and the
/// town loses `square`, where a save could be, for a line on a branch the fixture doesn't take.
const CHANGED: &str = concat!(
    ":: start default speaker=narrator\n",
    "> @arrive\n",
    "  The ferry finally docks.\n",
    "> @ask\n",
    "  Where to?\n",
    "  ? @town\n",
    "    Into town.\n",
    "    -> town\n",
    "  ? @harbour\n",
    "    Walk the harbour.\n",
    "    -> harbour\n",
    "\n",
    ":: town\n",
    ":if raining()\n",
    "  > @rain\n",
    "    Rain drums on the awnings.\n",
    "-> END\n",
    "\n",
    ":: harbour\n",
    "> @gulls\n",
    "  Gulls circle the masts.\n",
    "-> END\n",
);

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Recite",
            "-c",
            "user.email=recite@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// A repository whose `main` has the project at `BASE`, with the working tree at `source`.
fn project(source: &str) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    git(root, &["init", "-q", "-b", "main"]);
    write_project_manifest(root, MANIFEST);
    write_recite(root, "main.recite", BASE);
    write_file(root, "tests/town.toml", FIXTURE);
    write_file(root, "locales/fr.po", CATALOG);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "base"]);
    write_recite(root, "main.recite", source);
    temp
}

fn report(root: &Path, format: &str) -> String {
    let output = recite()
        .args(["report", "--since", "main", "--format", format])
        .arg(root)
        .assert_success();
    stdout(&output)
}

#[test]
fn text_report_summarises_each_part_of_a_change() {
    let temp = project(CHANGED);
    assert_eq!(
        report(temp.path(), "text"),
        concat!(
            "Dialogue changes since main\n",
            "  Lines: 2 added, 1 revised, 1 removed\n",
            "  Choices: 1 added, 0 revised, 1 removed\n",
            "  Removed IDs: square, stay. Translations and saves keyed on them no longer match.\n",
            "  Saved sessions: 4 of 5 save points still resume\n",
            "  Saves in these blocks fall back: town\n",
            "  No fixture reaches: rain, gulls, harbour\n",
            "  Branch arms the fixtures take: 1 of 2\n",
            "\n",
            "Translations\n",
            "  locales/fr.po: 4 entries to translate or review\n",
        )
    );
}

#[test]
fn markdown_report_marks_up_the_same_summary() {
    let temp = project(CHANGED);
    assert_eq!(
        report(temp.path(), "markdown"),
        concat!(
            "### Dialogue changes since `main`\n",
            "\n",
            "- Lines: 2 added, 1 revised, 1 removed\n",
            "- Choices: 1 added, 0 revised, 1 removed\n",
            "- Removed IDs: `square`, `stay`. Translations and saves keyed on them no longer match.\n",
            "- Saved sessions: 4 of 5 save points still resume\n",
            "- Saves in these blocks fall back: `town`\n",
            "- No fixture reaches: `rain`, `gulls`, `harbour`\n",
            "- Branch arms the fixtures take: 1 of 2\n",
            "\n",
            "#### Translations\n",
            "\n",
            "- `locales/fr.po`: 4 entries to translate or review\n",
        )
    );
}

#[test]
fn json_report_lists_every_id() {
    let temp = project(CHANGED);
    let document: serde_json::Value =
        serde_json::from_str(&report(temp.path(), "json")).expect("json");
    assert_eq!(
        document,
        serde_json::json!({
            "format_version": 1,
            "since": "main",
            "changes": {
                "lines": { "added": ["rain", "gulls"], "revised": ["arrive"], "removed": ["square"] },
                "choices": { "added": ["harbour"], "revised": [], "removed": ["stay"] },
                "saves": { "total": 5, "resumed": 4, "fallback_blocks": ["town"] },
                "reach": { "unreached": ["rain", "gulls", "harbour"], "arms_taken": 1, "arms_total": 2 },
                "translations": [{ "catalog": "locales/fr.po", "entries": 4 }],
            },
        })
    );
}

#[test]
fn an_unchanged_project_says_so() {
    let temp = project(BASE);
    assert_eq!(
        report(temp.path(), "text"),
        "Dialogue changes since main\n  No dialogue changed.\n"
    );
}

#[test]
fn a_project_without_fixtures_says_reach_is_unchecked() {
    let temp = project(&BASE.replace("The ferry docks.", "The ferry finally docks."));
    std::fs::remove_dir_all(temp.path().join("tests")).expect("remove fixtures");
    std::fs::remove_dir_all(temp.path().join("locales")).expect("remove catalogues");
    assert_eq!(
        report(temp.path(), "text"),
        concat!(
            "Dialogue changes since main\n",
            "  Lines: 0 added, 1 revised, 0 removed\n",
            "  Saved sessions: 5 of 5 save points still resume\n",
            "\n",
            "The project has no fixtures, so the report leaves out what fixtures reach.\n",
        )
    );
}

#[test]
fn a_long_list_of_ids_is_cut_short() {
    let lines = (1..=27).fold(String::new(), |mut lines, n| {
        let _ = write!(lines, "> @gone_{n:02}\n  Line {n}.\n");
        lines
    });
    let temp = project(&BASE.replace(":: town\n", &format!(":: town\n{lines}")));
    git(temp.path(), &["commit", "-q", "-am", "many lines"]);
    write_recite(temp.path(), "main.recite", BASE);
    let ids = (1..=25)
        .map(|n| format!("gone_{n:02}"))
        .collect::<Vec<_>>()
        .join(", ");
    let text = report(temp.path(), "text");
    let removed = text
        .lines()
        .find(|line| line.trim_start().starts_with("Removed IDs:"))
        .expect("removed IDs line");
    assert_eq!(
        removed.trim_start(),
        format!(
            "Removed IDs: {ids} and 2 more. Translations and saves keyed on them no longer match."
        )
    );
}

#[test]
fn a_change_that_leaves_the_dialogue_alone_says_so() {
    let temp = project(BASE);
    write_project_manifest(temp.path(), &format!("# The ferry town.\n{MANIFEST}"));
    assert_eq!(
        report(temp.path(), "text"),
        "Dialogue changes since main\n  No dialogue changed.\n"
    );
}

#[test]
fn an_untouched_broken_project_says_nothing_changed() {
    let broken = BASE.replace("    -> town\n", "    -> nowhere\n");
    let temp = project(&broken);
    git(temp.path(), &["commit", "-q", "-am", "broken"]);
    assert_eq!(
        report(temp.path(), "text"),
        "Dialogue changes since main\n  No dialogue changed.\n"
    );
    write_recite(
        temp.path(),
        "main.recite",
        &format!("# Still broken.\n{broken}"),
    );
    run(recite()
        .args(["report", "--since", "main"])
        .arg(temp.path()))
    .assert_failure()
    .assert_stderr_contains("nowhere");
}

#[test]
fn translations_count_changes_in_every_source_file() {
    let temp = project(BASE);
    let root = temp.path();
    write_recite(
        root,
        "quay.recite",
        ":: quay\n> @bell\n  A bell rings.\n-> END\n",
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "quay"]);
    write_recite(
        root,
        "quay.recite",
        ":: quay\n> @bell\n  A bell rings twice.\n> @horn\n  A horn answers.\n-> END\n",
    );
    let report = report(root, "text");
    assert!(
        report.ends_with("Translations\n  locales/fr.po: 2 entries to translate or review\n"),
        "{report}"
    );
}

#[test]
fn a_project_outside_git_says_so() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), MANIFEST);
    write_recite(temp.path(), "main.recite", BASE);
    run(recite()
        .args(["report", "--since", "main"])
        .arg(temp.path()))
    .assert_failure()
    .assert_stderr_contains("not a git repository");
}

#[test]
fn the_revision_errors_come_before_the_working_tree_errors() {
    let temp = project(&BASE.replace("    -> town\n", "    -> nowhere\n"));
    git(temp.path(), &["commit", "-q", "-am", "broken"]);
    write_recite(temp.path(), "main.recite", BASE);
    write_file(temp.path(), "schema.json", "{ not json");
    write_project_manifest(
        temp.path(),
        &MANIFEST.replace(
            "format_version = 1\n",
            "format_version = 1\n\n[project]\nschema = \"schema.json\"\n",
        ),
    );
    let mut command = recite();
    command.args(["report", "--since", "main"]).arg(temp.path());
    let output = run(&mut command);
    output.assert_failure();
    output.assert_stderr_contains("nowhere");
    output.assert_stderr_not_contains("schema.json");
}

#[test]
fn translations_count_past_a_catalogue_problem_with_unchanged_lines() {
    let temp = project(BASE);
    let root = temp.path();
    let plural_square = CATALOG
        .replace(
            "\"Language: fr\\n\"\n",
            "\"Language: fr\\n\"\n\"Plural-Forms: nplurals=2; plural=(n > 1);\\n\"\n",
        )
        .replace(
            "msgstr \"La place est calme.\"\n",
            concat!(
                "msgid_plural \"The squares are quiet.\"\n",
                "msgstr[0] \"La place est calme.\"\n",
                "msgstr[1] \"Les places sont calmes.\"\n",
            ),
        );
    write_file(root, "locales/fr.po", &plural_square);
    git(root, &["commit", "-q", "-am", "plural square"]);
    let mut status = recite();
    status.args(["catalog", "status"]).arg(root);
    run(&mut status)
        .assert_failure()
        .assert_stderr_contains("square");
    write_recite(
        root,
        "main.recite",
        &BASE.replace("The ferry docks.", "The ferry finally docks."),
    );
    let report = report(root, "text");
    assert!(
        report.ends_with("Translations\n  locales/fr.po: 1 entry to translate or review\n"),
        "{report}"
    );
}
