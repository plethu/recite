//! The report of the migration that names arguments of the same type.

use std::io::Write;

use recite_compiler::authoring::ArgumentNamesUpgrade;
use recite_ui::UiArg;

use super::Report;
use crate::error::CliError;
use crate::i18n::{Messages, MsgId};

/// Prints what the migration did or would do, and returns whether there was anything to say.
pub(super) fn report(
    upgrade: &ArgumentNamesUpgrade,
    report: Report<'_>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<bool, CliError> {
    if upgrade.upgraded == 0 {
        return Ok(false);
    }
    let message = if report.dry_run {
        MsgId::CliUpgradeWouldName
    } else {
        MsgId::CliUpgradeNamed
    };
    writeln!(
        stderr,
        "{}",
        messages.format(message, [("count", UiArg::from(upgrade.upgraded))])
    )?;
    Ok(true)
}
