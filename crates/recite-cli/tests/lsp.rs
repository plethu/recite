use std::io::{BufRead as _, Read as _, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};
use wait_timeout::ChildExt as _;

use crate::support::{CommandExt as _, OutputExt as _, recite, run};

#[test]
fn alias_and_subcommands_serve_lsp() {
    let directory = tempfile::tempdir().expect("tempdir");
    let config = directory.path().join("config.toml");
    std::fs::write(&config, "").expect("write user configuration");
    let alias = directory.path().join("ReCiTe-LsP.ExE");
    make_alias(Path::new(env!("CARGO_BIN_EXE_recite")), &alias);

    let mut alias_command = Command::new(&alias);
    alias_command.args(["--editor-flag", "--stdio", "--help"]);
    for mut command in [
        alias_command,
        with_lsp_args(&[]),
        with_lsp_args(&["--stdio"]),
        with_lsp_args(&["--"]),
    ] {
        let trace = tempfile::tempdir().expect("tempdir");
        let mut child = command
            .env("RECITE_CONFIG", &config)
            .env("RECITE_LSP_TRACE_DIR", trace.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn language server");
        let trace_path = trace.path().join(format!("{}.jsonl", child.id()));
        let mut input = child.stdin.take().expect("piped stdin");
        for mut message in [
            json!({"id": 1, "method": "initialize", "params": {"capabilities": {}}}),
            json!({"method": "initialized", "params": {}}),
            json!({"id": 2, "method": "shutdown", "params": null}),
            json!({"method": "exit"}),
        ] {
            message["jsonrpc"] = json!("2.0");
            let body = message.to_string();
            write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).expect("send request");
        }
        if child
            .wait_timeout(Duration::from_secs(30))
            .expect("wait for language server")
            .is_none()
        {
            child.kill().expect("kill timed-out language server");
            let _ = child.wait();
            panic!("{command:?} did not complete the shutdown handshake");
        }
        drop(input);

        let output = child.wait_with_output().expect("read server output");
        output.assert_success().assert_stderr("");
        let mut messages = output.stdout.as_slice();
        let initialized = read_message(&mut messages);
        assert_eq!(initialized["id"], 1);
        assert_eq!(
            initialized["result"]["serverInfo"],
            json!({"name": "recite-lsp", "version": env!("CARGO_PKG_VERSION")})
        );
        assert!(initialized["result"]["capabilities"].is_object());
        assert_eq!(
            read_message(&mut messages),
            json!({"jsonrpc": "2.0", "id": 2, "result": null})
        );
        assert_eq!(messages, b"");
        assert!(trace_path.is_file(), "{command:?} skipped trace setup");
    }

    Command::new(&alias)
        .arg("-V")
        .assert_success()
        .assert_stdout(concat!("recite-lsp ", env!("CARGO_PKG_VERSION"), "\n"));
    Command::new(&alias)
        .arg("--help")
        .assert_success()
        .assert_stdout_contains("Usage: recite-lsp [--version | --help]");
}

#[cfg(unix)]
#[test]
fn alias_with_a_non_utf8_parent_uses_the_invoked_basename() {
    use std::ffi::OsStr;
    use std::os::unix::{ffi::OsStrExt as _, process::CommandExt as _};

    recite()
        .arg0(OsStr::from_bytes(b"/non-utf8-\xff/recite-lsp"))
        .args(["--version", "--editor-flag"])
        .assert_success()
        .assert_stdout(concat!("recite-lsp ", env!("CARGO_PKG_VERSION"), "\n"));
}

#[test]
fn lsp_help_and_version_and_bad_flags_follow_cli_rules() {
    recite()
        .arg("--version")
        .assert_success()
        .assert_stdout(concat!("recite ", env!("CARGO_PKG_VERSION"), "\n"));
    recite()
        .arg("--help")
        .assert_success()
        .assert_stdout_contains("Start the Recite language server");

    let help = with_lsp_args(&["--help"]).assert_success();
    help.assert_stdout_contains("Usage: recite lsp [OPTIONS]");
    help.assert_stdout_contains("--stdio");
    help.assert_stdout_contains("Communicate over standard input and output (the default)");

    for (args, rejected) in [
        (&["--editor-flag"][..], "--editor-flag"),
        (&["--stdio", "--editor-flag"], "--editor-flag"),
        (&["--format", "structured"], "--format"),
        (&["--version"], "--version"),
    ] {
        run(&mut with_lsp_args(args))
            .assert_exit_code(2)
            .assert_stdout("")
            .assert_stderr_contains(rejected);
    }
}

fn with_lsp_args(args: &[&str]) -> Command {
    let mut command = recite();
    command.arg("lsp").args(args);
    command
}

#[cfg(unix)]
fn make_alias(binary: &Path, alias: &Path) {
    use std::os::unix::fs::symlink;

    symlink(binary, alias).expect("symlink to recite");
}

#[cfg(not(unix))]
fn make_alias(binary: &Path, alias: &Path) {
    if std::fs::hard_link(binary, alias).is_err() {
        std::fs::copy(binary, alias).expect("copy recite");
    }
}

fn read_message(input: &mut &[u8]) -> Value {
    let mut header = String::new();
    input.read_line(&mut header).expect("read Content-Length");
    let length = header
        .trim_end()
        .strip_prefix("Content-Length: ")
        .expect("Content-Length header")
        .parse()
        .expect("valid Content-Length");
    header.clear();
    input.read_line(&mut header).expect("read header separator");
    assert_eq!(header, "\r\n");
    let mut body = vec![0; length];
    input.read_exact(&mut body).expect("read JSON-RPC body");
    serde_json::from_slice(&body).expect("valid JSON-RPC body")
}
