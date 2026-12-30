//! Help text for `recite export` and `recite stats`.

use super::{set_about, set_arg_help, set_positional_arg_help};
use crate::i18n::{Messages, MsgId};

pub(super) fn localise(command: &mut clap::Command, messages: &Messages, path: &str) {
    let (about, options): (MsgId, &[(&'static str, MsgId)]) = if path == "export" {
        (
            MsgId::CliHelpCommandExport,
            &[
                ("to", MsgId::CliHelpArgExportTo),
                ("format", MsgId::CliHelpArgExportFormat),
                ("output", MsgId::CliHelpArgExportOutput),
                ("accept_partial", MsgId::CliHelpArgExportAcceptPartial),
                ("game", MsgId::CliHelpArgExportGame),
            ],
        )
    } else {
        (
            MsgId::CliHelpCommandStats,
            &[
                ("pace", MsgId::CliHelpArgStatsPace),
                ("longest", MsgId::CliHelpArgStatsLongest),
                ("format", MsgId::CliHelpArgStatsFormat),
            ],
        )
    };
    set_about(command, messages.text(about));
    set_positional_arg_help(
        command,
        "project_root",
        messages.text(MsgId::CliHelpArgProjectRoot),
        messages,
    );
    for (id, message) in [
        ("locale", MsgId::CliHelpArgScriptLocale),
        ("scenes", MsgId::CliHelpArgScriptScene),
        ("blocks", MsgId::CliHelpArgScriptBlock),
    ]
    .iter()
    .chain(options)
    {
        set_arg_help(command, id, messages.text(*message), messages);
        if path == "export" && matches!(*id, "locale" | "scenes" | "blocks") {
            *command = std::mem::take(command).mut_arg(id, |arg| arg.help_heading("--to script"));
        }
    }
}
