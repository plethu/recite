use std::fs::File;
use tracing_subscriber::fmt::time::Uptime;
const USAGE: &str = "\
recite-lsp: the Recite language server

Editors start it and talk to it over standard input and output; there is
nothing to run by hand. See https://recite.plethu.co.uk/ for editor setup.

Usage: recite-lsp [--version | --help]
";

fn main() {
    // Editors may pass their own flags, such as --stdio; only these two are the server's.
    match std::env::args().nth(1).as_deref() {
        Some("--version" | "-V") => {
            println!("recite-lsp {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h") => {
            print!("{USAGE}");
            return;
        }
        _ => {}
    }
    if let Err(error) = configure_trace() {
        eprintln!("recite-lsp: cannot configure native trace: {error}");
        std::process::exit(1);
    }
    if let Err(error) = recite_lsp::run_stdio() {
        eprintln!("recite-lsp: {error}");
        std::process::exit(1);
    }
}

fn configure_trace() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let Some(directory) = std::env::var_os("RECITE_LSP_TRACE_DIR") else {
        return Ok(());
    };
    let path = std::path::PathBuf::from(directory).join(format!("{}.jsonl", std::process::id()));
    let file = File::create_new(path)?;
    tracing_subscriber::fmt()
        .json()
        .with_timer(Uptime::default())
        .with_thread_ids(true)
        .with_writer(std::sync::Mutex::new(file))
        .with_max_level(tracing::Level::TRACE)
        .try_init()?;
    Ok(())
}
