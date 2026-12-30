//! Library entry point for the `recite` command-line interface.
//!
//! Most users run the binary. The library surface exists so tests, packagers,
//! and host tooling can execute the same CLI parser and command dispatcher
//! without spawning a child process.
//!
//! CLI commands are user-facing wrappers around the parser, compiler, schema,
//! project, and runtime crates. Library integrations that need structured data
//! should prefer those lower-level crates directly.
//!
//! # Example
//!
//! ```no_run
//! use std::ffi::OsString;
//!
//! let _status = recite_cli::run([
//!     OsString::from("recite"),
//!     OsString::from("--help"),
//! ]);
//! ```

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

mod args;
mod assets;
mod cli_help;
mod commands;
mod diagnostics;
mod dialogue_locale;
mod error;
mod fs;
mod game_code;
mod i18n;
mod ink;
mod item_number;
mod migration;
mod play;
mod runtime_fixture;
mod runtime_format;
mod schema_bindings;
mod schema_export;
mod schema_freshness;
mod schema_inspection;
mod script_layout;
mod shell;
mod structured;
mod tui;
pub mod watch;

use args::Command;
use error::CliError;
use i18n::{Messages, UiLocale};
use tui::TuiSettings;

const SUCCESS: ExitCode = ExitCode::SUCCESS;

pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let cli = match cli_help::parse(args) {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            // clap exits 0 for help and version and 2 for a usage error.
            return ExitCode::from(u8::try_from(error.exit_code()).unwrap_or(2));
        }
    };
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let error_messages = error_messages_for_command(&cli.command);

    if cli.command.structured_invocation().is_some() {
        return match structured::run(cli.command, &mut stdout, &error_messages) {
            Ok(exit_code) => exit_code,
            Err(error) => {
                let message = error.to_user_message(&error_messages);
                let _ = writeln!(stderr, "error: {message}");
                ExitCode::from(1)
            }
        };
    }

    // Human output is coloured only on a terminal, under the same NO_COLOR/CLICOLOR and
    // configured colour mode as the TUI.
    let color = TuiSettings::load(None).map_or_else(
        |_| TuiSettings::default().color_enabled(),
        |settings| settings.color_enabled(),
    );
    let stderr_columns = io::stderr()
        .is_terminal()
        .then(|| crossterm::terminal::size().ok())
        .flatten()
        .map(|(width, _)| usize::from(width));
    ink::configure(
        color && io::stdout().is_terminal(),
        color && io::stderr().is_terminal(),
        stderr_columns,
    );
    let fixture_run = match &cli.command {
        Command::Run(args) => Some(args.clone()),
        Command::Trace(args) => Some(args.runtime.clone()),
        _ => None,
    };
    let result = commands::run_command(cli.command, &mut stdout, &mut stderr, &error_messages);

    match result {
        Ok(()) => SUCCESS,
        Err(error) if error.is_broken_pipe() => SUCCESS,
        Err(CliError::Diagnostics) => ExitCode::from(1),
        Err(error) => {
            let message = error.to_user_message(&error_messages);
            let _ = writeln!(stderr, "error: {message}");
            if let Some(hint) = fixture_run
                .and_then(|args| runtime_fixture::recording_hint(&args, &error, &error_messages))
            {
                let _ = writeln!(stderr, "{hint}");
            }
            ExitCode::from(1)
        }
    }
}

fn error_messages_for_command(command: &Command) -> Messages {
    let keymap = match command {
        Command::Play(args) => args.keymap,
        _ => None,
    };
    TuiSettings::load(keymap)
        .and_then(|settings| Messages::load(&settings.locale))
        .unwrap_or_else(|_| default_messages())
}

// Invariant: the embedded default UI catalog is bundled with the CLI binary.
#[allow(
    clippy::expect_used,
    reason = "the embedded default UI catalog is a required CLI resource"
)]
fn default_messages() -> Messages {
    Messages::load(&UiLocale::default()).expect("embedded default UI catalog must load")
}
