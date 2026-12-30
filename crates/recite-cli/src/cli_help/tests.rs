use super::grouped_command;
use unicode_width::UnicodeWidthStr;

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
    fn walk(command: &clap::Command, path: &str) {
        for sub in command.get_subcommands().filter(|sub| !sub.is_hide_set()) {
            let name = sub.get_name();
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase()),
                "`{path} {name}` should be one word; express variants as options"
            );
            walk(sub, &format!("{path} {name}"));
        }
    }
    walk(
        &<crate::args::Cli as clap::CommandFactory>::command(),
        "recite",
    );
}

#[test]
fn every_top_level_command_is_in_a_help_group() {
    let command = <crate::args::Cli as clap::CommandFactory>::command();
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

#[test]
fn every_argument_has_localised_help() {
    fn walk(command: &clap::Command, path: &str) {
        for arg in command.get_arguments().filter(|arg| !arg.is_hide_set()) {
            assert!(
                arg.get_help()
                    .is_some_and(|help| !help.to_string().is_empty()),
                "`{path}` argument `{}` has no help text",
                arg.get_id()
            );
        }
        for sub in command.get_subcommands() {
            walk(sub, &format!("{path} {}", sub.get_name()));
        }
    }
    let mut command = <crate::args::Cli as clap::CommandFactory>::command();
    super::localise_command(&mut command, &super::default_messages());
    walk(&command, "recite");
}
