mod keys;
mod subcommands;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::IsTerminal;

use clap::builder::styling::{AnsiColor, Style, Styles};
use clap::{Arg, ArgAction, CommandFactory, Error, FromArgMatches};

use crate::args::Cli;
use crate::i18n::{Messages, MsgId, UiLocale};
use crate::tui::TuiSettings;

pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Cli, Error> {
    let args = args.into_iter().collect::<Vec<_>>();
    let messages = if requests_help(&args) {
        help_messages()
    } else {
        default_messages()
    };
    let mut command = Cli::command();
    localise_command(&mut command, &messages);
    group_subcommands(&mut command, &messages);
    let matches = command.try_get_matches_from_mut(args)?;
    Cli::from_arg_matches(&matches).map_err(|error| error.format(&mut command))
}

// Clap owns the syntax-error renderer (including its English labels and
// punctuation); its public API lets us localise command metadata and help,
// but not replace those built-in error templates. The CLI deliberately keeps
// this narrow host-owned residual rather than treating `Error::to_string()`
// as a Recite UI resource.

fn help_messages() -> Messages {
    // Recover through the required embedded default catalog when needed.
    Messages::load(&TuiSettings::help_locale()).unwrap_or_else(|_| default_messages())
}

/// Shell generators can include hidden subcommands. Give them only public commands
/// before the grouped help template hides the flat list.
pub(crate) fn completion_command() -> clap::Command {
    let messages = default_messages();
    let cli = Cli::command();
    let mut command = clap::Command::new(cli.get_name().to_owned())
        .about(messages.text(MsgId::CliHelpAbout))
        .version(env!("CARGO_PKG_VERSION"))
        .subcommands(
            cli.get_subcommands()
                .filter(|sub| !sub.is_hide_set())
                .cloned(),
        );
    subcommands::localise_children(&mut command, &messages);
    command
}

fn localise_command(command: &mut clap::Command, messages: &Messages) {
    *command = std::mem::take(command)
        .about(messages.text(MsgId::CliHelpAbout))
        .help_template(help_template(messages))
        .subcommand_help_heading(messages.text(MsgId::CliHelpCommandsHeading))
        .next_help_heading(messages.text(MsgId::CliHelpOptionsHeading))
        .styles(styles())
        .term_width(help_wrap_width())
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(help_arg(messages))
        .arg(version_arg(messages));

    subcommands::localise_children(command, messages);
}

/// Top-level commands grouped as on the documentation's CLI page. Clap prints one subcommand
/// heading, so the groups are rendered into the template and the flat list is hidden.
const COMMAND_GROUPS: [(MsgId, &[&str]); 6] = [
    (
        MsgId::CliHelpGroupAuthoring,
        &["new", "validate", "prose", "fmt", "id", "block", "import"],
    ),
    (
        MsgId::CliHelpGroupBuilding,
        &["compile", "project", "schema", "watch", "save"],
    ),
    (
        MsgId::CliHelpGroupLocalisation,
        &["extract", "catalog", "recording"],
    ),
    (
        MsgId::CliHelpGroupRunning,
        &["run", "trace", "coverage", "report", "play", "bench"],
    ),
    (MsgId::CliHelpGroupScripts, &["export", "stats"]),
    (MsgId::CliHelpGroupHelp, &["explain", "completions", "help"]),
];

fn group_subcommands(command: &mut clap::Command, messages: &Messages) {
    let abouts: BTreeMap<_, _> = command
        .get_subcommands_mut()
        .filter(|sub| {
            COMMAND_GROUPS
                .iter()
                .any(|(_, names)| names.contains(&sub.get_name()))
        })
        .map(|sub| {
            *sub = std::mem::take(sub).hide(true);
            (
                sub.get_name().to_owned(),
                sub.get_about().map(ToString::to_string).unwrap_or_default(),
            )
        })
        .collect();
    let about = |name: &str| {
        abouts
            .get(name)
            .cloned()
            .unwrap_or_else(|| messages.text(MsgId::CliHelpArgHelp))
    };
    let width = COMMAND_GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter())
        .map(|name| name.len())
        .max()
        .unwrap_or(0);
    let mut groups = String::new();
    let columns = columns();
    let header = header_style();
    for (heading, names) in COMMAND_GROUPS {
        let _ = writeln!(
            groups,
            "{}{}:{}",
            header.render(),
            messages.text(heading),
            header.render_reset()
        );
        for name in names {
            groups.push_str(&grouped_command(name, &about(name), width, columns));
            groups.push('\n');
        }
        groups.push('\n');
    }
    // Hidden subcommands drop `<COMMAND>` from the generated usage, so it is restated.
    let usage = format!("{} <COMMAND>", command.get_name());
    *command = std::mem::take(command)
        .override_usage(usage)
        .help_template(format!(
            "{{about}}\n\n{} {{usage}}\n\n{groups}{{all-args}}{{after-help}}",
            messages.text(MsgId::CliHelpUsageHeading)
        ));
}

/// Help wraps to the terminal, capped where lines stop being comfortable to read.
const MAX_HELP_COLUMNS: usize = 100;

fn columns() -> usize {
    crossterm::terminal::size()
        .map(|(width, _)| usize::from(width))
        .unwrap_or(80)
        .min(MAX_HELP_COLUMNS)
}

/// Option help wraps on a terminal; piped help keeps one line per option for grep (clap reads 0
/// as no wrapping).
fn help_wrap_width() -> usize {
    if std::io::stdout().is_terminal() {
        columns()
    } else {
        0
    }
}

/// Headings take the teal label ink and commands stay in the reader's own foreground, matching
/// the human diagnostics. Clap strips these styles when colour is off.
fn styles() -> Styles {
    Styles::styled()
        .header(header_style())
        .usage(header_style())
        .literal(Style::new().bold())
        .placeholder(Style::new())
        .error(AnsiColor::Red.on_default().bold())
        .valid(AnsiColor::Cyan.on_default().bold())
        .invalid(AnsiColor::Yellow.on_default().bold())
}

fn header_style() -> Style {
    AnsiColor::Cyan.on_default().bold()
}

fn grouped_command(name: &str, about: &str, name_width: usize, columns: usize) -> String {
    let (prefix, indent) = if columns < name_width + 28 {
        ("    ".to_owned(), "    ".to_owned())
    } else {
        (
            format!("  {name:<name_width$}  "),
            " ".repeat(name_width + 4),
        )
    };
    let description = textwrap::fill(
        about,
        textwrap::Options::new(columns.max(1))
            .initial_indent(&prefix)
            .subsequent_indent(&indent),
    );
    if columns < name_width + 28 {
        format!("  {name}\n{description}")
    } else {
        description
    }
}

fn help_template(messages: &Messages) -> String {
    format!(
        "{{about}}\n\n{} {{usage}}\n\n{{all-args}}{{after-help}}",
        messages.text(MsgId::CliHelpUsageHeading)
    )
}

fn help_arg(messages: &Messages) -> Arg {
    Arg::new("help")
        .short('h')
        .long("help")
        .action(ArgAction::Help)
        .help(messages.text(MsgId::CliHelpArgHelp))
        .help_heading(messages.text(MsgId::CliHelpOptionsHeading))
}

fn version_arg(messages: &Messages) -> Arg {
    Arg::new("version")
        .short('V')
        .long("version")
        .action(ArgAction::Version)
        .help(messages.text(MsgId::CliHelpArgVersion))
        .help_heading(messages.text(MsgId::CliHelpOptionsHeading))
}

// Invariant: the embedded default UI catalog is bundled with the CLI binary.
#[allow(
    clippy::expect_used,
    reason = "the embedded default UI catalog is a required CLI resource"
)]
fn default_messages() -> Messages {
    Messages::load(&UiLocale::default()).expect("embedded default UI catalog must load")
}

fn requests_help(args: &[OsString]) -> bool {
    for (index, arg) in args.iter().skip(1).enumerate() {
        match arg.to_str() {
            Some("help") if index == 0 => return true,
            Some("-h" | "--help") => return true,
            Some("--") => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests;
