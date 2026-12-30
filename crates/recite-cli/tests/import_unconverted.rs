#![cfg(test)]
//! What `recite import` says about the passages it leaves to convert, and `--check` once they are.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::support;
use support::*;

const UNSUPPORTED: &str = include_str!("../../../fixtures/import/unsupported.yarn");
const UNSUPPORTED_TWEE: &str = include_str!("../../../fixtures/import/unsupported.twee");
const UNSUPPORTED_INK: &str = include_str!("../../../fixtures/import/unsupported.ink");

const SCRIPT: &str = "title: Start\n---\nNadia: Back again? #line:again\n<<once>>\n    Nadia: Rye, {$gold + 1}.\n<<endonce>>\n===\n";

fn import(folder: &Path, script: &str) -> PathBuf {
    import_file(folder, "shop.yarn", script)
}

fn import_file(folder: &Path, name: &str, script: &str) -> PathBuf {
    write_file(folder, name, script);
    let output = run(recite().current_dir(folder).args([
        "import",
        name,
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
fn a_staged_import_resolves_its_guide_from_the_final_project() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    write_file(root, "shop.yarn", UNSUPPORTED);
    fs::create_dir(root.join("stage")).unwrap();
    run(recite().current_dir(root).args([
        "import",
        "shop.yarn",
        "--format",
        "structured",
        "--accept-partial",
        "--output",
        "stage/project",
        "--guide-root",
        "published",
    ]))
    .assert_success();
    assert!(!root.join("published").exists());
    let guide = fs::read_to_string(root.join("stage/project/MIGRATION.md")).unwrap();
    assert!(
        guide.contains("\nrecite import ../shop.yarn --check .\n"),
        "{guide}"
    );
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

/// Each script has something for each pattern.
#[test]
fn every_example_in_the_instructions_is_valid() {
    assert_examples_are_valid("shop.yarn", UNSUPPORTED, 8);
    assert_examples_are_valid("shop.ink", UNSUPPORTED_INK, 7);
    assert_examples_are_valid("shop.twee", UNSUPPORTED_TWEE, 7);
}

fn assert_examples_are_valid(name: &str, script: &str, count: usize) {
    let temp = TempDir::new().expect("tempdir");
    let project = import_file(temp.path(), name, script);
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    let examples = instructions.split("```recite\n").skip(1);
    let examples = examples.filter_map(|rest| rest.split("```").next());
    let examples = examples.collect::<Vec<_>>();
    assert_eq!(examples.len(), count, "{instructions}");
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
    output.assert_stderr_contains("shop.yarn:5: \"Nadia: Rye, {$gold + 1}.\" isn't in the project");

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
        (
            "> speaker=Omar @again\n  Back again?\n> speaker=Nadia @rye\n  Rye, {next_gold}.\n",
            Some("shop.recite:2: \"Back again?\" is said by Omar, but by Nadia in ../shop.yarn:3"),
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

/// A person has to compare these, so the check can't say that the project is the same.
#[test]
fn a_check_lists_the_lines_that_it_cannot_read() {
    let temp = TempDir::new().expect("tempdir");
    let script =
        "title: Start\n---\nHi.\n<<once>>\n    [b=]Half[/b] off. #line:half\n<<endonce>>\n===\n";
    let project = import(temp.path(), script);
    check(&project).assert_failure();
    let source = ":: Start default\n> @hi\n  Hi.\n> @half\n  Half off.\n-> END\n";
    write_file(&project, "src/shop.recite", source);
    let output = check(&project);
    output.assert_success();
    output.assert_stderr_contains("shop.yarn:5: Recite can't read this line");
    output.assert_stderr_contains("the same text for the other 1 line or choice");
}

/// Only the script's own IDs have to stay as they are.
#[test]
fn a_check_finds_lines_whose_generated_ids_have_changed() {
    let temp = TempDir::new().expect("tempdir");
    let project = import(temp.path(), "title: Start\n---\nHi.\nHi.\nBye.\n===\n");
    let source = |last: &str| format!(":: Start default\n> @a\n  Hi.\n> @b\n  Hi.\n{last}-> END\n");
    write_file(&project, "src/shop.recite", &source("> @c\n  Bye.\n"));
    check(&project).assert_success();
    write_file(&project, "src/shop.recite", &source(""));
    let output = check(&project);
    output.assert_failure();
    output.assert_stderr_contains("shop.yarn:5: \"Bye.\" isn't in the project");
}

#[test]
fn a_check_compares_an_ink_story() {
    let temp = TempDir::new().expect("tempdir");
    let story =
        "=== shop\n# speaker: ada\n{Rye.|Oats.} #id:rye\n{gold + 1}, please. #id:pay\n-> END\n";
    let project = import_file(temp.path(), "shop.ink", story);
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    for text in [
        "converted from Ink.",
        "has an `#id:` tag",
        "\nrecite import ../shop.ink --check .\n",
    ] {
        assert!(instructions.contains(text), "{text}\n{instructions}");
    }
    let check = || {
        run(recite()
            .current_dir(&project)
            .args(["import", "../shop.ink", "--check", "."]))
    };
    let output = check();
    output.assert_failure();
    output.assert_stderr_contains("shop.ink:3: `@rye` isn't in the project");
    let source =
        ":: shop default\n> speaker=ada @rye\n  Rye.\n> @pay\n  {price}, please.\n-> END\n";
    write_file(&project, "src/shop.recite", source);
    let output = check();
    output.assert_success();
    output.assert_stderr_contains("the same text for the other 1 line or choice");
}

#[test]
fn a_check_compares_a_twine_story() {
    let temp = TempDir::new().expect("tempdir");
    let story = ":: Shop\nAda: Rye.\n<<linkreplace \"Look\">>Oats.<</linkreplace>>\nBye <<audio \"bell\" play>>\n[[Leave|Shop]]\n";
    let project = import_file(temp.path(), "shop.twee", story);
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    for text in [
        "converted from Twine.",
        "\n4. Leave the ID out of each new line and choice.\n",
        "\nrecite import ../shop.twee --check .\n",
    ] {
        assert!(instructions.contains(text), "{text}\n{instructions}");
    }
    let check = || {
        run(recite()
            .current_dir(&project)
            .args(["import", "../shop.twee", "--check", "."]))
    };
    let output = check();
    output.assert_failure();
    output.assert_stderr_contains("shop.twee:3: Recite can't read this line");
    output.assert_stderr_contains("shop.twee:4: \"Bye <<audio");
    let source = concat!(
        ":: Shop default\n> speaker=Ada @rye\n  Rye.\n? @look\n  Look\n  -> Shop_look\n\n",
        ":: Shop_look\n> @oats\n  Oats.\n> @bye\n  Bye\n! immediate play_sound(\"bell\")\n",
        "? @leave\n  Leave\n  -> Shop\n",
    );
    write_file(&project, "src/shop.recite", source);
    let output = check();
    output.assert_success();
    output.assert_stderr_contains("the same text for the other 3 lines and choices");
}

#[test]
fn a_check_refuses_other_formats() {
    let temp = TempDir::new().expect("tempdir");
    let project = import(temp.path(), "title: Start\n---\nHi.\n===\n");
    write_file(temp.path(), "shop.json", "[]");
    let output =
        run(recite()
            .current_dir(&project)
            .args(["import", "../shop.json", "--check", "."]));
    output.assert_failure();
    output.assert_stderr_contains("--check only compares .ink, .twee and .yarn files");
}

#[cfg(unix)]
#[test]
fn the_command_in_the_instructions_works_from_a_linked_folder() {
    let temp = TempDir::new().expect("tempdir");
    let elsewhere = temp.path().join("deep/elsewhere");
    fs::create_dir_all(&elsewhere).expect("folder");
    symlink(&elsewhere, temp.path().join("link")).expect("link");
    write_file(temp.path(), "shop.yarn", SCRIPT);
    run(recite().current_dir(temp.path()).args([
        "import",
        "shop.yarn",
        "--accept-partial",
        "--output",
        "link/shop",
    ]))
    .assert_success();
    let instructions = elsewhere.join("shop/MIGRATION.md");
    let instructions = fs::read_to_string(instructions).expect("instructions");
    assert!(
        instructions.contains("\nrecite import ../../../shop.yarn --check .\n"),
        "{instructions}"
    );
}

#[test]
fn guidance_comes_from_unsupported_constructs_instead_of_passage_fragments() {
    for (file, script, example, misleading) in [
        (
            "shop.yarn",
            "title: Start\n---\n<<once>>\n    Nadia: Is visited( a function?\n<<endonce>>\n===\n",
            "Once",
            "Visited nodes",
        ),
        (
            "shop.ink",
            "=== shop ===\nHello.\n<- other // {one|two}\n-> END\n=== other ===\nBye.\n-> END\n",
            "Threads",
            "Sequences",
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<audio \"either(1)\" play>>\n",
            "Sound and pictures",
            "Random choices",
        ),
    ] {
        let temp = TempDir::new().unwrap();
        let project = import_file(temp.path(), file, script);
        let guide = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
        assert!(guide.contains(&format!("### {example}\n")), "{guide}");
        assert!(!guide.contains(misleading), "{guide}");
        assert_eq!(guide.matches("- [ ]").count(), 1, "{guide}");
    }
}

#[test]
fn an_isolated_unsupported_construct_gets_its_migration_section() {
    let mut failures = Vec::new();
    for (file, script, expected) in [
        (
            "shop.twee",
            ":: Shop\nHello.\nYou have <<= $gold + 1>>.\n",
            &["Calculations"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<print either(\"rain\", \"sun\")>>\n",
            &["Random choices"][..],
        ),
        (
            "shop.twee",
            ":: StoryData\n{\"format\":\"Harlowe\"}\n:: Shop\nHello.\n(set: $gold to (random: 1, 6))\n",
            &["Random choices"][..],
        ),
        (
            "shop.yarn",
            "title: Start\n---\nHello.\n<<set $met = visited(\"Start\")>>\n===\n",
            &["Visited nodes"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<link \"Look\">>Hi.<</link>>\n",
            &["Links"][..],
        ),
        (
            "shop.twee",
            ":: StoryData\n{\"format\":\"Harlowe\"}\n:: Shop\nHello.\n(link: \"Look\")[Hi.]\n",
            &["Links"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n[[Look at <<= $gold + 1>>|Shop]]\n",
            &["Calculations", "Links"][..],
        ),
        (
            "shop.ink",
            "VAR gold = 0\n=== shop ===\nHello.\nYou have {gold + 1 > 3: enough|too little}.\n-> END\n",
            &["Calculations"][..],
        ),
    ] {
        let temp = TempDir::new().unwrap();
        let project = import_file(temp.path(), file, script);
        let guide = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
        let sections: Vec<_> = guide
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .filter(|heading| !heading.starts_with('`'))
            .collect();
        if sections != expected {
            failures.push(format!("{script}\nExpected {expected:?}, got {sections:?}"));
        }
        assert_eq!(guide.matches("- [ ]").count(), 1, "{guide}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
