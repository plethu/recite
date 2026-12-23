//! Help text for `recite schema` and its verbs.

use super::{localise_group, set_about, set_arg_help};
use crate::i18n::{Messages, MsgId};

pub(super) fn localise(command: &mut clap::Command, messages: &Messages, path: &str) {
    let (about, arguments): (_, &[_]) = match path {
        "schema inspect" => (
            MsgId::CliHelpCommandSchemaInspect,
            &[("schema", MsgId::CliHelpArgSchemaInspection)],
        ),
        "schema export" => (
            MsgId::CliHelpCommandSchemaExport,
            &[
                ("schema", MsgId::CliHelpArgSchemaInspection),
                ("output", MsgId::CliHelpArgOutputSchema),
                ("producer_kind", MsgId::CliHelpArgProducerKind),
                ("producer_id", MsgId::CliHelpArgProducerId),
            ],
        ),
        "schema check" => (
            MsgId::CliHelpCommandSchemaCheck,
            &[("project_root", MsgId::CliHelpArgSchemaFreshRoot)],
        ),
        "schema bindings" => (
            MsgId::CliHelpCommandSchemaBindings,
            &[("project_root", MsgId::CliHelpArgProjectRoot)],
        ),
        _ => return localise_group(command, messages, MsgId::CliHelpCommandSchema, path),
    };
    set_about(command, messages.text(about));
    for (id, message) in arguments {
        set_arg_help(command, id, messages.text(*message), messages);
    }
}
