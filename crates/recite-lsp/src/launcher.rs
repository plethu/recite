use std::error::Error;
use std::ffi::OsStr;
use std::fs::File;
use std::path::PathBuf;
use std::process::{self, ExitCode};
use std::sync::Mutex;
use tracing_subscriber::fmt::time::Uptime;

const USAGE: &str = "\
recite-lsp: the Recite language server

Editors start it and talk to it over standard input and output; there is
nothing to run by hand. See https://recite.plethu.co.uk/ for editor setup.

Usage: recite-lsp [--version | --help]
";

/// Launches the stdio server with the legacy editor-facing arguments, excluding `argv[0]`.
pub fn run_stdio_cli(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> ExitCode {
    // Editors may pass their own flags, such as --stdio; only these two are the server's.
    let first = args.into_iter().next();
    match first.as_ref().map(AsRef::as_ref) {
        Some(arg) if arg == "--version" || arg == "-V" => {
            println!("recite-lsp {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(arg) if arg == "--help" || arg == "-h" => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    if let Err(error) = configure_trace() {
        eprintln!("recite-lsp: cannot configure native trace: {error}");
        return ExitCode::FAILURE;
    }
    if let Err(error) = crate::run_stdio() {
        eprintln!("recite-lsp: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn configure_trace() -> Result<(), Box<dyn Error + Send + Sync>> {
    let Some(directory) = std::env::var_os("RECITE_LSP_TRACE_DIR") else {
        return Ok(());
    };
    let path = PathBuf::from(directory).join(format!("{}.jsonl", process::id()));
    let file = File::create_new(path)?;
    tracing_subscriber::fmt()
        .json()
        .with_timer(Uptime::default())
        .with_thread_ids(true)
        .with_writer(Mutex::new(file))
        .with_max_level(tracing::Level::TRACE)
        .try_init()?;
    Ok(())
}
