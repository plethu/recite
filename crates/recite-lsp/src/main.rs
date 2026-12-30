use std::process::ExitCode;

fn main() -> ExitCode {
    recite_lsp::run_stdio_cli(std::env::args_os().skip(1))
}
