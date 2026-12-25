#![cfg(test)]
//! What `recite import` says about the passages it leaves to convert, and `--check` once they are.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::support;
use support::*;

const UNSUPPORTED: &str = include_str!("../../../fixtures/import/unsupported.yarn");

const SCRIPT: &str = "title: Start\n---\nNadia: Back again? #line:again\n<<once>>\n    Nadia: Rye, {$gold + 1}.\n<<endonce>>\n===\n";

fn import(folder: &Path, script: &str) -> PathBuf {
    write_file(folder, "shop.yarn", script);
    let output = run(recite().current_dir(folder).args([
        "import",
        "shop.yarn",
        "--accept-partial",
        "--output",
        "shop",
    ]));
    output.assert_success();
    folder.join("shop")
}

fn check(project: &Path) -> std::process::Output {
    run(recite()
        .current_dir(project)
        .args(["import", "../shop.yarn", "--check", "."]))
}

#[test]
fn instructions_list_each_passage_and_the_command_that_checks_them() {
    let temp = TempDir::new().expect("tempdir");
    let project = import(temp.path(), UNSUPPORTED);
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    let source = fs::read_to_string(project.join("src/shop.recite")).expect("source");
    let left = source.lines().enumerate();
    let left = left.filter_map(|(index, line)| Some((index + 1, line.strip_prefix("# TODO: ")?)));
    let left = left.collect::<Vec<_>>();
    assert_eq!(left.len(), 12, "{source}");
    for (line, passage) in left {
        assert!(
            instructions
                .lines()
                .any(|item| item.starts_with(&format!("- [ ] Line {line}, in `"))
                    && item.ends_with(&format!("`: `{passage}`"))),
            "{line}: {passage}\n{instructions}"
        );
    }
    assert!(instructions.contains("\nrecite import ../shop.yarn --check .\n"));
    check(&project).assert_failure();
    let project = temp.path().join("shop");
    run(recite().args(["project", "validate"]).arg(project)).assert_success();
}

/// The script has something for each pattern.
#[test]
fn every_example_in_the_instructions_is_valid() {
    let temp = TempDir::new().expect("tempdir");
    let project = import(temp.path(), UNSUPPORTED);
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    let examples = instructions.split("```recite\n").skip(1);
    let examples = examples.filter_map(|rest| rest.split("```").next());
    let examples = examples.collect::<Vec<_>>();
    assert_eq!(examples.len(), 7, "{instructions}");
    for example in examples {
        let file = write_file(temp.path(), "example.recite", example);
        run(recite().arg("validate").arg(&file)).assert_success();
        run(recite().args(["fmt", "--check"]).arg(&file)).assert_success();
    }
    let schema = instructions.split("```json\n{").nth(1);
    let schema = schema.and_then(|rest| rest.split("```").next());
    let schema = format!("{{\"schema_version\": 1,{}", schema.unwrap_or_default());
    let schema = write_file(temp.path(), "schema.json", &schema);
    run(recite().args(["schema", "inspect"]).arg(&schema)).assert_success();
    for link in instructions.split("](#").skip(1) {
        let anchor = link.split(')').next().unwrap_or_default().replace('-', " ");
        let mut headings = instructions
            .lines()
            .filter_map(|line| line.strip_prefix("##"));
        assert!(
            headings.any(|heading| heading.trim_start_matches('#').trim().to_lowercase() == anchor),
            "{anchor}"
        );
    }
}

#[test]
fn an_import_with_nothing_left_has_no_instructions() {
    let temp = TempDir::new().expect("tempdir");
    let project = import(temp.path(), "title: Start\n---\nHi.\n===\n");
    assert!(!project.join("MIGRATION.md").exists());
    let output = check(&project);
    output.assert_success();
    output.assert_stderr_contains("the project has the same text for 1 line or choice");
}

#[test]
fn a_check_finds_what_is_missing_or_changed() {
    let temp = TempDir::new().expect("tempdir");
    let project = import(temp.path(), SCRIPT);
    let output = check(&project);
    output.assert_failure();
    output.assert_stderr_contains("shop.yarn:5: \"Rye, {value}.\" isn't in the project");

    for (source, problem) in [
        (
            "> speaker=Nadia @again\n  Back again?\n> speaker=Nadia @rye\n  Rye, {next_gold}.\n",
            None,
        ),
        (
            "> speaker=Nadia @again\n  Back so soon?\n> speaker=Nadia @rye\n  Rye, {next_gold}.\n",
            Some("shop.recite:2: \"Back so soon?\" was \"Back again?\" in ../shop.yarn:3"),
        ),
        (
            "> speaker=Nadia @back\n  Back again?\n> speaker=Nadia @rye\n  Rye, {next_gold}.\n",
            Some("shop.yarn:3: `@again` isn't in the project: \"Back again?\""),
        ),
    ] {
        let source = format!(":: Start default\n{source}-> END\n");
        write_file(&project, "src/shop.recite", &source);
        let output = check(&project);
        match problem {
            None => {
                output.assert_success();
            }
            Some(problem) => {
                output.assert_failure();
                output.assert_stderr_contains(problem);
            }
        }
    }
}
