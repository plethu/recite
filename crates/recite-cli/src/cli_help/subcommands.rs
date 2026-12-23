//! Localised command and argument metadata; clap owns parsing.
use super::{assign_headings, help_arg, help_template};
use crate::i18n::{Messages, MsgId};

mod args;
mod project;
mod prose;
mod recording;
mod save;
mod script;

use args::{
    localise_paths, localise_project_schema, localise_runtime_args, localise_schema, set_about,
    set_arg_help, set_positional_arg_help,
};

/// Localise `command` and, for noun groups, everything beneath it. Entries are keyed by the full
/// command path (`schema check`), so the same verb can exist under two nouns.
pub(super) fn localise(command: &mut clap::Command, messages: &Messages, parent: &str) {
    let path = if parent.is_empty() {
        command.get_name().to_owned()
    } else {
        format!("{parent} {}", command.get_name())
    };
    *command = std::mem::take(command)
        .help_template(help_template(messages))
        .next_help_heading(messages.text(MsgId::CliHelpOptionsHeading))
        .disable_help_flag(true)
        .arg(help_arg(messages));

    match path.as_str() {
        "import" => {
            set_about(command, messages.text(MsgId::CliHelpCommandImport));
            set_positional_arg_help(
                command,
                "inputs",
                messages.text(MsgId::CliHelpArgImportInput),
                messages,
            );
            localise_schema(command, messages);
            for (id, message) in [
                ("from", MsgId::CliHelpArgImportFrom),
                ("mapping", MsgId::CliHelpArgImportMapping),
                ("output", MsgId::CliHelpArgImportOutputDir),
                ("accept_partial", MsgId::CliHelpArgImportAcceptPartial),
            ] {
                set_arg_help(command, id, messages.text(message), messages);
            }
        }
        "validate" => {
            set_about(command, messages.text(MsgId::CliHelpCommandValidate));
            localise_schema(command, messages);
            set_arg_help(
                command,
                "only",
                messages.text(MsgId::CliHelpArgOnly),
                messages,
            );
            localise_paths(command, messages);
            localise_project_schema(command, messages);
        }
        "compile" => {
            set_about(command, messages.text(MsgId::CliHelpCommandCompile));
            set_arg_help(
                command,
                "output",
                messages.text(MsgId::CliHelpArgOutputCompile),
                messages,
            );
            localise_schema(command, messages);
            localise_paths(command, messages);
            localise_project_schema(command, messages);
        }
        "extract" => {
            set_about(command, messages.text(MsgId::CliHelpCommandExtract));
            set_arg_help(
                command,
                "output",
                messages.text(MsgId::CliHelpArgOutputExtract),
                messages,
            );
            localise_schema(command, messages);
            localise_paths(command, messages);
            localise_project_schema(command, messages);
        }
        "id check" => {
            set_about(command, messages.text(MsgId::CliHelpCommandIdCheck));
            localise_paths(command, messages);
            set_arg_help(
                command,
                "since",
                messages.text(MsgId::CliHelpArgSince),
                messages,
            );
            set_arg_help(
                command,
                "allow_removed",
                messages.text(MsgId::CliHelpArgAllowRemoved),
                messages,
            );
        }
        "id assign" => {
            set_about(command, messages.text(MsgId::CliHelpCommandIdAssign));
            localise_paths(command, messages);
            set_arg_help(
                command,
                "dry_run",
                messages.text(MsgId::CliHelpArgIdsDryRun),
                messages,
            );
            set_arg_help(
                command,
                "check",
                messages.text(MsgId::CliHelpArgIdsCheck),
                messages,
            );
        }
        "id rename" | "id reassign" => {
            let rename = path == "id rename";
            let about = if rename {
                MsgId::CliHelpCommandIdRename
            } else {
                MsgId::CliHelpCommandIdReassign
            };
            set_about(command, messages.text(about));
            let mut positionals = vec![("target", MsgId::CliHelpArgIdTarget)];
            if rename {
                positionals.push(("new_id", MsgId::CliHelpArgNewId));
            }
            positionals.push(("paths", MsgId::CliHelpArgIdPaths));
            // `mut_arg` moves an argument to the end; keep usage order explicit.
            for (order, (id, help)) in positionals.into_iter().enumerate() {
                set_positional_arg_help(command, id, messages.text(help), messages);
                *command = std::mem::take(command).mut_arg(id, |arg| arg.display_order(order));
            }
            set_arg_help(
                command,
                "catalogs",
                messages.text(MsgId::CliHelpArgCatalog),
                messages,
            );
        }
        "schema inspect" => {
            set_about(command, messages.text(MsgId::CliHelpCommandSchemaInspect));
            set_positional_arg_help(
                command,
                "schema",
                messages.text(MsgId::CliHelpArgSchemaInspection),
                messages,
            );
        }
        "schema export" => {
            set_about(command, messages.text(MsgId::CliHelpCommandSchemaExport));
            set_arg_help(
                command,
                "schema",
                messages.text(MsgId::CliHelpArgSchemaInspection),
                messages,
            );
            set_arg_help(
                command,
                "output",
                messages.text(MsgId::CliHelpArgOutputSchema),
                messages,
            );
            set_arg_help(
                command,
                "producer_kind",
                messages.text(MsgId::CliHelpArgProducerKind),
                messages,
            );
            set_arg_help(
                command,
                "producer_id",
                messages.text(MsgId::CliHelpArgProducerId),
                messages,
            );
        }
        "schema check" => {
            set_about(command, messages.text(MsgId::CliHelpCommandSchemaCheck));
            set_positional_arg_help(
                command,
                "project_root",
                messages.text(MsgId::CliHelpArgSchemaFreshRoot),
                messages,
            );
        }
        "schema bindings" => {
            set_about(command, messages.text(MsgId::CliHelpCommandSchemaBindings));
            set_positional_arg_help(
                command,
                "project_root",
                messages.text(MsgId::CliHelpArgProjectRoot),
                messages,
            );
        }
        "catalog status" | "catalog refresh" => {
            let about = if path == "catalog status" {
                MsgId::CliHelpCommandCatalogStatus
            } else {
                MsgId::CliHelpCommandCatalogRefresh
            };
            set_about(command, messages.text(about));
            set_positional_arg_help(
                command,
                "project_root",
                messages.text(MsgId::CliHelpArgProjectRoot),
                messages,
            );
            set_arg_help(
                command,
                "catalogs",
                messages.text(MsgId::CliHelpArgCatalogInclude),
                messages,
            );
            if path == "catalog status" {
                set_arg_help(
                    command,
                    "check",
                    messages.text(MsgId::CliHelpArgCatalogCheck),
                    messages,
                );
                set_arg_help(
                    command,
                    "format",
                    messages.text(MsgId::CliHelpArgCatalogFormat),
                    messages,
                );
            }
        }
        "catalog" => localise_group(command, messages, MsgId::CliHelpCommandCatalog, &path),
        "recording" => localise_group(command, messages, MsgId::CliHelpCommandRecording, &path),
        "recording status" | "recording export" | "recording import" => {
            recording::localise(command, messages, &path);
        }
        "id" => localise_group(command, messages, MsgId::CliHelpCommandId, &path),
        "block" => localise_group(command, messages, MsgId::CliHelpCommandBlock, &path),
        "block rename" => {
            set_about(command, messages.text(MsgId::CliHelpCommandBlockRename));
            let positionals = [
                ("block", MsgId::CliHelpArgBlockTarget),
                ("new_name", MsgId::CliHelpArgNewBlockName),
                ("paths", MsgId::CliHelpArgIdPaths),
            ];
            // `mut_arg` moves an argument to the end; keep usage order explicit.
            for (order, (id, help)) in positionals.into_iter().enumerate() {
                set_positional_arg_help(command, id, messages.text(help), messages);
                *command = std::mem::take(command).mut_arg(id, |arg| arg.display_order(order));
            }
        }
        "prose" | "prose check" => prose::localise(command, messages, &path),
        "fmt" => {
            set_about(command, messages.text(MsgId::CliHelpCommandFmt));
            set_arg_help(
                command,
                "check",
                messages.text(MsgId::CliHelpArgFmtCheck),
                messages,
            );
            localise_paths(command, messages);
        }
        "project" | "project validate" | "project upgrade" => {
            project::localise(command, messages, &path);
        }
        "schema" => localise_group(command, messages, MsgId::CliHelpCommandSchema, &path),
        "save" | "save impact" | "save inspect" => save::localise(command, messages, &path),
        "new" => {
            set_about(command, messages.text(MsgId::CliHelpCommandNew));
            set_arg_help(
                command,
                "path",
                messages.text(MsgId::CliHelpArgNewPath),
                messages,
            );
        }
        "explain" => {
            set_about(command, messages.text(MsgId::CliHelpCommandExplain));
            set_arg_help(
                command,
                "code",
                messages.text(MsgId::CliHelpArgDiagnosticCode),
                messages,
            );
        }
        "watch" => {
            set_about(command, messages.text(MsgId::CliHelpCommandWatch));
            set_arg_help(
                command,
                "project_root",
                messages.text(MsgId::CliHelpArgProjectRoot),
                messages,
            );
            set_arg_help(
                command,
                "baseline",
                messages.text(MsgId::CliHelpArgWatchSaveBaseline),
                messages,
            );
        }
        "run" => {
            set_about(command, messages.text(MsgId::CliHelpCommandRun));
            localise_runtime_args(command, messages, MsgId::CliHelpArgAssetRun);
        }
        "trace" => {
            set_about(command, messages.text(MsgId::CliHelpCommandTrace));
            localise_runtime_args(command, messages, MsgId::CliHelpArgAssetRun);
            set_arg_help(
                command,
                "metrics",
                messages.text(MsgId::CliHelpArgMetrics),
                messages,
            );
        }
        "coverage" => {
            set_about(command, messages.text(MsgId::CliHelpCommandCoverage));
            localise_runtime_args(command, messages, MsgId::CliHelpArgAssetRun);
            set_positional_arg_help(
                command,
                "asset",
                messages.text(MsgId::CliHelpArgCoverageAsset),
                messages,
            );
            for (id, message) in [
                ("fixture", MsgId::CliHelpArgCoverageFixture),
                ("require", MsgId::CliHelpArgCoverageRequire),
                ("max_steps", MsgId::CliHelpArgCoverageMaxSteps),
                ("generate_missing", MsgId::CliHelpArgCoverageGenerateMissing),
                ("format", MsgId::CliHelpArgCoverageFormat),
            ] {
                set_arg_help(command, id, messages.text(message), messages);
            }
        }
        "report" => {
            set_about(command, messages.text(MsgId::CliHelpCommandReport));
            set_positional_arg_help(
                command,
                "project_root",
                messages.text(MsgId::CliHelpArgProjectRoot),
                messages,
            );
            for (id, message) in [
                ("since", MsgId::CliHelpArgReportSince),
                ("format", MsgId::CliHelpArgReportFormat),
            ] {
                set_arg_help(command, id, messages.text(message), messages);
            }
        }
        "export" | "stats" => script::localise(command, messages, &path),
        "play" => {
            set_about(command, messages.text(MsgId::CliHelpCommandPlay));
            for (id, message) in [
                ("target", MsgId::CliHelpArgAssetPlay),
                ("scene", MsgId::CliHelpArgScene),
                ("record", MsgId::CliHelpArgPlayRecord),
                ("block", MsgId::CliHelpArgBlockProject),
                ("ui", MsgId::CliHelpArgUi),
                ("keymap", MsgId::CliHelpArgKeymap),
                ("locale", MsgId::CliHelpArgDialogueLocale),
                ("catalog", MsgId::CliHelpArgDialogueCatalog),
            ] {
                set_arg_help(command, id, messages.text(message), messages);
            }
        }
        "bench" => {
            set_about(command, messages.text(MsgId::CliHelpCommandBench));
            for (id, message) in [
                ("target", MsgId::CliHelpArgBenchTarget),
                ("scale", MsgId::CliHelpArgBenchScale),
                ("group", MsgId::CliHelpArgBenchGroup),
                ("format", MsgId::CliHelpArgBenchFormat),
                ("output", MsgId::CliHelpArgBenchOutput),
                ("baseline", MsgId::CliHelpArgBenchBaseline),
                ("samples", MsgId::CliHelpArgBenchSamples),
            ] {
                set_arg_help(command, id, messages.text(message), messages);
            }
        }
        "completions" => {
            set_about(command, messages.text(MsgId::CliHelpCommandCompletions));
            set_arg_help(
                command,
                "shell",
                messages.text(MsgId::CliHelpArgCompletionsShell),
                messages,
            );
        }
        _ => {}
    }
    assign_headings(command, messages);
}

/// A noun group lists its verbs under the localised heading. Clap's built-in `help` subcommand is
/// disabled because it is English-only; `--help` on the group and on each verb remain.
fn localise_group(command: &mut clap::Command, messages: &Messages, about: MsgId, path: &str) {
    set_about(command, messages.text(about));
    *command = std::mem::take(command)
        .subcommand_help_heading(messages.text(MsgId::CliHelpCommandsHeading))
        .disable_help_subcommand(true)
        .subcommand_required(true)
        .arg_required_else_help(true);
    for subcommand in command.get_subcommands_mut() {
        localise(subcommand, messages, path);
    }
}
