//! Help text for `recite project` and its verbs.

use super::{localise_group, set_about, set_arg_help};
use crate::i18n::{Messages, MsgId};

pub(super) fn localise(command: &mut clap::Command, messages: &Messages, path: &str) {
    let (about, arguments): (_, &[_]) = match path {
        "project validate" => (
            MsgId::CliHelpCommandProjectValidate,
            &[
                ("project_root", MsgId::CliHelpArgProjectRoot),
                ("fresh", MsgId::CliHelpArgProjectFresh),
            ],
        ),
        "project upgrade" => (
            MsgId::CliHelpCommandProjectUpgrade,
            &[
                ("project_root", MsgId::CliHelpArgProjectRoot),
                ("schema_source", MsgId::CliHelpArgUpgradeSchemaSource),
                ("dry_run", MsgId::CliHelpArgUpgradeDryRun),
            ],
        ),
        _ => return localise_group(command, messages, MsgId::CliHelpCommandProject, path),
    };
    set_about(command, messages.text(about));
    for (id, message) in arguments {
        set_arg_help(command, id, messages.text(*message), messages);
    }
}
