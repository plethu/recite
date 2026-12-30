//! Command metadata shared by parsing and shell completion.
use clap::Arg;

use super::{help_arg, help_template, keys};
use crate::i18n::{Messages, MsgId};

pub(super) fn child_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}-{name}")
    }
}

pub(super) fn localise_children(command: &mut clap::Command, messages: &Messages) {
    for child in command.get_subcommands_mut() {
        localise(child, messages, "");
    }
}

pub(super) fn localise(command: &mut clap::Command, messages: &Messages, parent: &str) {
    let path = child_path(parent, command.get_name());
    let mut localised = std::mem::take(command)
        .help_template(help_template(messages))
        .next_help_heading(messages.text(MsgId::CliHelpOptionsHeading))
        .disable_help_flag(true)
        .arg(help_arg(messages));

    if !localised.is_hide_set() {
        if let Some(about) = keys::command_key(&path).and_then(|id| messages.checked_text(id)) {
            localised = localised.about(about);
        }
        if localised.has_subcommands() {
            // Clap's built-in help verb has English metadata.
            localised = localised
                .subcommand_help_heading(messages.text(MsgId::CliHelpCommandsHeading))
                .disable_help_subcommand(true)
                .subcommand_required(true)
                .arg_required_else_help(true);
        }
        for child in localised.get_subcommands_mut() {
            localise(child, messages, &path);
        }
    }
    *command = localise_arguments(localised, messages, &path);
}

fn localise_arguments(
    mut command: clap::Command,
    messages: &Messages,
    path: &str,
) -> clap::Command {
    let arguments = messages.text(MsgId::CliHelpArgumentsHeading);
    let options = messages.text(MsgId::CliHelpOptionsHeading);
    let machine = messages.text(MsgId::CliHelpMachineOutputHeading);
    let visible = !command.is_hide_set();
    // mut_arg moves its argument to the end. Clap takes heading order from the first
    // argument in each section, and shell completions also observe this order.
    let mut order: Vec<_> = command
        .get_arguments()
        .map(|arg| (argument_order(path, arg), arg.get_id().clone()))
        .collect();
    order.sort_by_key(|(rank, _)| *rank);
    for (_, id) in order {
        let id = id.as_str();
        command = command.mut_arg(id, |mut arg| {
            if let Some(order) = positional_display_order(path, id) {
                arg = arg.display_order(order);
            }
            let heading = match id {
                "format" | "invocation_id" => machine.as_str(),
                "locale" | "scenes" | "blocks" if path == "export" => "--to script",
                _ if arg.is_positional() => arguments.as_str(),
                _ => options.as_str(),
            };
            if visible
                && let Some(help) =
                    keys::argument_key(path, id).and_then(|message| messages.checked_text(message))
            {
                arg = arg.help(help);
            }
            arg.help_heading(heading.to_owned())
        });
    }
    command
}

fn argument_order(path: &str, arg: &Arg) -> u8 {
    if arg.is_positional() {
        return 0;
    }
    match (path, arg.get_id().as_str()) {
        ("schema-check", "help") => 5,
        (_, "help") => 1,
        ("export", "locale" | "scenes" | "blocks") => 2,
        ("import", "schema") | ("validate", "only") => 2,
        ("play", "block") => 4,
        ("play", "ui" | "keymap" | "locale" | "catalog") => 5,
        ("export", "invocation_id") => 6,
        (_, "format" | "invocation_id") => 7,
        _ => 3,
    }
}

fn positional_display_order(path: &str, id: &str) -> Option<usize> {
    let ids: &[_] = match path {
        "block-rename" => &["block", "new_name", "paths"],
        "id-rename" => &["target", "new_id", "paths"],
        "id-reassign" => &["target", "paths"],
        _ => return None,
    };
    ids.iter().position(|candidate| *candidate == id)
}
