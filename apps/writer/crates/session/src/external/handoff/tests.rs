use super::*;

#[cfg(unix)]
#[test]
fn explicit_editor_command_reports_success_and_nonzero_exit_status() -> Result<(), String> {
    let mut command = std::process::Command::new("/bin/sh");
    command.args(["-c", "exit 0"]);
    Handoff::command(command)?.wait()?;
    let mut command = std::process::Command::new("/bin/sh");
    command.args(["-c", "exit 7"]);
    let error = Handoff::command(command)?.wait().unwrap_err();
    assert!(error.contains("7"));
    assert!(error.contains("Check the configured editor command"));
    Ok(())
}

#[test]
fn absent_editor_program_and_disconnected_launcher_report_failure() -> Result<(), String> {
    let command = std::process::Command::new("/recite-test-missing/editor");
    assert!(Handoff::command(command)?.wait().is_err());
    let (sender, exit) = async_channel::bounded(1);
    drop(sender);
    assert_eq!(Handoff { exit }.wait(), Err(LAUNCHER_STOPPED.into()));
    Ok(())
}
