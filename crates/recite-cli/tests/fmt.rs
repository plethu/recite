#![cfg(test)]
//! `recite fmt` rewrites sources in the canonical layout, reports files it can't trust without
//! touching them, and with `--check` changes nothing.

use std::fs;

use serde_json::Value;
use tempfile::TempDir;

use crate::support;
use support::*;

const MESSY: &str = ":: start default\n>  @ffee6p8\n    Hello.\n\n\n->END\n";
const CANONICAL: &str = ":: start default\n> @ffee6p8\n  Hello.\n\n-> END\n";
const BADLY_INDENTED: &str = ":: start default\n> @kq7m2xd\n    Hello.\n  -> END\n";

#[test]
fn formats_the_project_sources_and_leaves_canonical_ones_alone() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    let messy = write_recite(temp.path(), "src/messy.recite", MESSY);
    let tidy = write_recite(temp.path(), "src/tidy.recite", CANONICAL);

    let formatted = run(recite().current_dir(temp.path()).arg("fmt"));
    formatted.assert_success();
    formatted.assert_stderr_contains("formatted ");
    formatted.assert_stderr_contains("messy.recite");
    formatted.assert_stderr_not_contains("tidy.recite");
    formatted.assert_stderr_contains("formatted 1 of 2 files");
    assert_eq!(fs::read_to_string(&messy).expect("source"), CANONICAL);
    assert_eq!(fs::read_to_string(&tidy).expect("source"), CANONICAL);

    let again = run(recite().current_dir(temp.path()).arg("fmt"));
    again.assert_success();
    again.assert_stderr_contains("2 files, already formatted");
}

#[test]
fn each_file_takes_the_indent_of_its_own_project() {
    let temp = TempDir::new().expect("tempdir");
    let tabs = temp.path().join("tabs");
    write_project_manifest(&tabs, "[format]\nindent = \"tab\"\n");
    let tabbed = write_recite(&tabs, "src/messy.recite", MESSY);
    let loose = write_recite(temp.path(), "loose.recite", MESSY);

    run(recite().arg("fmt").arg(&tabbed).arg(&loose)).assert_success();
    assert_eq!(
        fs::read_to_string(&tabbed).expect("source"),
        CANONICAL.replace("\n  ", "\n\t")
    );
    assert_eq!(fs::read_to_string(&loose).expect("source"), CANONICAL);
}

#[test]
fn an_unreadable_indent_setting_formats_nothing() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "[format]\nindent = 3\n");
    let messy = write_recite(temp.path(), "src/messy.recite", MESSY);
    let output = run(recite().arg("fmt").arg(&messy));
    output.assert_failure();
    output.assert_stderr_contains("2, 4 or \"tab\"");
    assert_eq!(fs::read_to_string(&messy).expect("source"), MESSY);
}

#[test]
fn check_lists_the_files_to_format_and_changes_nothing() {
    let temp = TempDir::new().expect("tempdir");
    let messy = write_recite(temp.path(), "messy.recite", MESSY);
    let checked = run(recite().args(["fmt", "--check"]).arg(&messy));
    assert_diagnostic_failure(&checked);
    checked.assert_stderr_contains("would format ");
    checked.assert_stderr_contains("1 file is not formatted; run `recite fmt` to format it");
    assert_eq!(fs::read_to_string(&messy).expect("source"), MESSY);

    run(recite().arg("fmt").arg(&messy)).assert_success();
    run(recite().args(["fmt", "--check"]).arg(&messy)).assert_success();
}

#[test]
fn a_file_named_by_several_paths_is_formatted_once() {
    let temp = TempDir::new().expect("tempdir");
    let messy = write_recite(temp.path(), "messy.recite", MESSY);
    let output =
        run(recite()
            .current_dir(temp.path())
            .args(["fmt", "messy.recite", "./messy.recite", "."]));
    output.assert_success();
    output.assert_stderr_contains("formatted 1 of 1 file");
    assert_eq!(fs::read_to_string(&messy).expect("source"), CANONICAL);
}

#[test]
fn a_file_with_errors_is_reported_and_left_alone_while_the_rest_are_formatted() {
    let temp = TempDir::new().expect("tempdir");
    let broken = write_recite(temp.path(), "broken.recite", BADLY_INDENTED);
    let messy = write_recite(temp.path(), "messy.recite", MESSY);
    let output = run(recite().arg("fmt").arg(temp.path()));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_PARSE007");
    assert_eq!(fs::read_to_string(&broken).expect("source"), BADLY_INDENTED);
    assert_eq!(fs::read_to_string(&messy).expect("source"), CANONICAL);
}

#[test]
fn structured_output_lists_formatted_and_unformatted_files() {
    let temp = TempDir::new().expect("tempdir");
    let messy = write_recite(temp.path(), "messy.recite", MESSY);

    let checked = run(recite()
        .args(["fmt", "--check", "--format", "structured"])
        .args(["--invocation-id", "fmt-1"])
        .arg(&messy));
    checked
        .assert_failure()
        .assert_exit_code(1)
        .assert_stderr("");
    let records = records(&checked);
    assert_eq!(records[0]["command"], "fmt");
    assert_eq!(records[1]["status"], "content_diagnostics");
    assert_eq!(records[1]["invocation_id"], "fmt-1");
    assert_eq!(records[1]["data"]["diagnostics"], Value::Array(Vec::new()));
    assert_eq!(records[1]["data"]["formatted"], Value::Array(Vec::new()));
    let unformatted = records[1]["data"]["unformatted"].to_string();
    assert!(unformatted.contains("messy.recite"), "{unformatted}");

    let written = run(recite().args(["fmt", "--format", "structured"]).arg(&messy));
    written.assert_success().assert_stderr("");
    let records = self::records(&written);
    assert_eq!(records[1]["status"], "success");
    assert_eq!(records[1]["data"]["unformatted"], Value::Array(Vec::new()));
    let formatted = records[1]["data"]["formatted"].to_string();
    assert!(formatted.contains("messy.recite"), "{formatted}");
    assert_eq!(fs::read_to_string(&messy).expect("source"), CANONICAL);
}

#[test]
fn formats_mixed_boolean_spellings_without_rewriting_them() {
    let temp = TempDir::new().expect("tempdir");
    let source = concat!(
        ":: start default\n",
        "# ! && ||\n",
        ":if !asked(and=\"!&&||\")&&(knows() or curious())\n",
        "    >  @ffee6p8\n",
        "        Punctuation ! && || in prose.\n",
        "    ?  requires=(!asked(and=\"!\")||not(knows())) @rthh7ab\n",
        "        Ask anyway.\n",
        "        ->END\n",
        "    ! immediate ring(\"!&&||\")\n",
        "->END\n",
    );
    let path = write_recite(temp.path(), "operators.recite", source);
    run(recite().arg("fmt").arg(&path)).assert_success();
    assert_eq!(
        fs::read_to_string(&path).expect("source"),
        concat!(
            ":: start default\n",
            "# ! && ||\n",
            ":if !asked(and=\"!&&||\")&&(knows() or curious())\n",
            "  > @ffee6p8\n",
            "    Punctuation ! && || in prose.\n",
            "  ? requires=(!asked(and=\"!\")||not(knows())) @rthh7ab\n",
            "    Ask anyway.\n",
            "    -> END\n",
            "  ! immediate ring(\"!&&||\")\n",
            "-> END\n",
        )
    );
    run(recite().args(["fmt", "--check"]).arg(&path)).assert_success();
}
