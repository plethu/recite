//! `project validate`, optionally only for compiled-asset freshness, and `project upgrade`.

use std::io::Write;
use std::path::Path;

use crate::args::ProjectCommand;
use crate::diagnostics::{Subject, report_diagnostics, report_success};
use crate::error::CliError;
use crate::fs::{check_fresh, validate_project};
use crate::i18n::Messages;

pub(super) mod upgrade;

pub(super) fn run(
    command: ProjectCommand,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    match command {
        ProjectCommand::Validate(args) => {
            let validate = if args.fresh {
                check_fresh
            } else {
                validate_project
            };
            project_check(&args.project_root, validate, stderr, messages)
        }
        ProjectCommand::Upgrade(args) => upgrade::run(&args, stderr, messages),
    }
}

fn project_check(
    project_root: &Path,
    validate: fn(&Path) -> Result<Vec<recite_core::Diagnostic>, CliError>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let diagnostics = validate(project_root)?;
    let reported = report_diagnostics(stderr, messages, diagnostics.iter())?;
    if recite_core::has_errors(&diagnostics) {
        return Err(CliError::Diagnostics);
    }
    if reported == 0 {
        report_success(stderr, messages, Subject::Project)?;
    }
    Ok(())
}
