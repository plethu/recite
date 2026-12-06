#![cfg(test)]
//! `--version` and `--help` answer without starting the server; anything else an editor passes
//! still starts it.

use std::io::Write;
use std::process::{Command, Stdio};

fn recite_lsp() -> Command {
    Command::new(env!("CARGO_BIN_EXE_recite-lsp"))
}

#[test]
fn version_and_help_answer_without_a_client() {
    let version = recite_lsp()
        .arg("--version")
        .output()
        .expect("run recite-lsp");
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        format!("recite-lsp {}\n", env!("CARGO_PKG_VERSION"))
    );

    let help = recite_lsp().arg("-h").output().expect("run recite-lsp");
    assert!(help.status.success());
    assert!(
        String::from_utf8_lossy(&help.stdout).starts_with("recite-lsp: the Recite language server")
    );
}

#[test]
fn editor_flags_still_start_the_server() {
    let mut server = recite_lsp()
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start recite-lsp");
    let exit = r#"{"jsonrpc":"2.0","method":"exit"}"#;
    write!(
        server.stdin.take().expect("stdin"),
        "Content-Length: {}\r\n\r\n{exit}",
        exit.len()
    )
    .expect("send exit");
    let output = server.wait_with_output().expect("server exits");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("recite-lsp: the Recite language server"),
        "--stdio printed usage instead of serving"
    );
}
