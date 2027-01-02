#![cfg(test)]
//! `recite completions SHELL` prints a script that completes every command, nested ones included.

use crate::support;
use support::*;

#[test]
fn each_shell_gets_a_script_naming_every_command() {
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let output = run(recite().args(["completions", shell]));
        output.assert_success().assert_stderr("");
        let script = String::from_utf8_lossy(&output.stdout);
        assert!(
            !script.contains("publish-conversion"),
            "{shell} suggests an internal command"
        );
        // Top-level commands are hidden from clap's flat help list, but not from completion.
        for command in [
            "validate",
            "play",
            "upgrade",
            "completions",
            "rename",
            "lsp",
            "stdio",
        ] {
            assert!(script.contains(command), "{shell} lacks {command}");
        }
    }
}

#[test]
fn descriptions_come_from_the_localised_help() {
    let output = run(recite().args(["completions", "fish"]));
    output
        .assert_stdout_contains("Create a project with a first scene and a fixture that plays it");
}

#[test]
fn an_unknown_shell_is_refused() {
    run(recite().args(["completions", "tcsh"])).assert_failure();
}
