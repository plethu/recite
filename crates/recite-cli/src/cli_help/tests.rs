use std::collections::BTreeMap;

use clap::builder::StyledStr;
use clap::{Arg, Command, CommandFactory};
use unicode_width::UnicodeWidthStr;

use super::{default_messages, grouped_command, keys, localise_command};
use crate::args::Cli;
use crate::i18n::Messages;

#[test]
fn grouped_help_wraps_descriptions_with_continuation_indentation() {
    let about = "Inspect the schema produced by a provider and report its structured metadata.";
    for columns in [58, 80, 100] {
        let text = grouped_command("schema inspect", about, 31, columns);
        assert!(text.lines().all(|line| line.width() <= columns));
        assert!(text.lines().skip(1).all(|line| line.starts_with("    ")));
        assert!(
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .ends_with(about)
        );
    }
}

#[test]
fn every_command_is_one_word() {
    fn walk(command: &Command, path: &str) {
        for sub in command.get_subcommands().filter(|sub| !sub.is_hide_set()) {
            let name = sub.get_name();
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase()),
                "`{path} {name}` should be one word; express variants as options"
            );
            walk(sub, &format!("{path} {name}"));
        }
    }
    walk(&Cli::command(), "recite");
}

#[test]
fn every_top_level_command_is_in_a_help_group() {
    let command = Cli::command();
    let grouped: Vec<&str> = super::COMMAND_GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter().copied())
        .collect();
    for sub in command.get_subcommands().filter(|sub| !sub.is_hide_set()) {
        assert!(
            grouped.contains(&sub.get_name()),
            "`recite {}` is missing from COMMAND_GROUPS, so top-level help lists it apart",
            sub.get_name()
        );
    }
}

fn unresolved_help(command: &Command, messages: &Messages, path: &str, missing: &mut Vec<String>) {
    if command.is_hide_set() {
        return;
    }
    let name = if path.is_empty() { "recite" } else { path };
    let matches_fluent = |id: Option<_>, rendered: Option<&StyledStr>| {
        id.and_then(|id| messages.checked_text(id))
            .zip(rendered)
            .is_some_and(|(fluent, rendered)| fluent == rendered.to_string())
    };
    if !matches_fluent(keys::command_key(path), command.get_about()) {
        missing.push(name.to_owned());
    }
    for arg in command.get_arguments().filter(|arg| !arg.is_hide_set()) {
        let id = arg.get_id().as_str();
        if !matches_fluent(keys::argument_key(path, id), arg.get_help()) {
            missing.push(format!("{name}: {id}"));
        }
    }
    for child in command.get_subcommands() {
        let child_path = super::subcommands::child_path(path, child.get_name());
        unresolved_help(child, messages, &child_path, missing);
    }
}

#[test]
fn every_visible_command_and_argument_renders_fluent_help() {
    let messages = default_messages();
    let mut command = Cli::command();
    localise_command(&mut command, &messages);

    let mut missing = Vec::new();
    unresolved_help(&command, &messages, "", &mut missing);
    assert!(missing.is_empty(), "missing Fluent help: {missing:?}");
}

#[test]
fn clap_about_and_help_do_not_count_as_fluent_coverage() {
    let messages = default_messages();
    let mut command = Command::new("validate")
        .about("English description")
        .arg(Arg::new("untranslated_arg").help("English help"))
        .subcommand(Command::new("untranslated").about("English description"));
    super::subcommands::localise(&mut command, &messages, "");
    let mut missing = Vec::new();
    unresolved_help(&command, &messages, "validate", &mut missing);
    assert_eq!(
        missing,
        ["validate: untranslated_arg", "validate-untranslated"]
    );
}

#[test]
fn full_path_and_legacy_keys_render_fixture_overrides() {
    let default = recite_ui::DEFAULT_RESOURCE;
    let fixture = include_str!("../../../recite-ui/resources/test/en-GB.ftl");
    let overrides: BTreeMap<_, _> = fixture
        .lines()
        .filter_map(|line| line.split_once(" = ").map(|(key, _)| (key, line)))
        .collect();
    // The catalog accepts locale overlays only as complete resources.
    let overlay = default
        .lines()
        .map(|line| {
            line.split_once(" = ")
                .and_then(|(key, _)| overrides.get(key).copied())
                .unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let messages = Messages::from_resources(
        "en-GB".parse().expect("fixture locale"),
        [
            ("en-US".parse().expect("default locale"), default.to_owned()),
            ("en-GB".parse().expect("fixture locale"), overlay),
        ],
    )
    .expect("complete fixture overlay");
    assert_eq!(messages.locale(), "en-GB");

    let mut command = Cli::command();
    localise_command(&mut command, &messages);
    let compile = command.find_subcommand("compile").expect("compile command");
    let play = command.find_subcommand("play").expect("play command");
    assert_eq!(
        compile.get_about().map(ToString::to_string).as_deref(),
        Some("Compile dialogue source to a MessagePack .recitec artefact")
    );
    let mut lsp = command.find_subcommand("lsp").expect("lsp command").clone();
    let lsp_help = lsp.render_long_help().to_string();
    assert!(lsp_help.contains("Launch the Recite language server"));
    assert!(lsp_help.contains("Use standard input and output (the default transport)"));

    let mut play = play.clone();
    assert!(
        play.render_long_help()
            .to_string()
            .contains("compiled .recitec artefact to play")
    );
}

#[test]
fn parsed_lsp_is_a_protocol_command_without_structured_cli_output() {
    use crate::args::Command;

    for (args, explicit_stdio) in [
        (&["recite", "lsp", "--stdio"][..], true),
        (&["recite", "lsp", "--"], false),
    ] {
        let cli = super::parse(args.iter().map(Into::into).collect()).expect("valid lsp command");
        assert!(matches!(cli.command, Command::Lsp { stdio } if stdio == explicit_stdio));
        assert!(cli.command.structured_invocation().is_none());
    }
}
