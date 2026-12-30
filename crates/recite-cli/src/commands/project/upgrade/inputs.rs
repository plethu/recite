//! The report of the migration from `bind=` to the game's inputs.

use std::io::Write;

use recite_compiler::authoring::{HoldReason, InputsUpgrade};
use recite_ui::UiArg;

use super::Report;
use crate::diagnostics::report_note;
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

/// Prints what the migration did or would do, and returns whether there was anything to say.
pub(super) fn report(
    upgrade: &InputsUpgrade,
    report: Report<'_>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<bool, CliError> {
    if upgrade.upgraded == 0
        && upgrade.held.is_empty()
        && upgrade.retained_plural_metadata.is_empty()
    {
        return Ok(false);
    }
    if let Some(schema) = report.schema_source {
        let message = if report.dry_run {
            MsgId::CliUpgradeWouldDeclare
        } else {
            MsgId::CliUpgradeDeclared
        };
        for declaration in &upgrade.declarations {
            let arguments = [
                ("name", declaration.name.clone()),
                ("type", declaration.value_type.spelling().to_owned()),
                ("schema", display_path(schema)),
            ];
            writeln!(stderr, "{}", messages.format(message, arguments))?;
        }
    }
    for declaration in &upgrade.declarations {
        if declaration.disagreement.is_empty() {
            continue;
        }
        let types = declaration
            .disagreement
            .iter()
            .map(|(value_type, count)| format!("{} ({count})", value_type.spelling()))
            .collect::<Vec<_>>()
            .join(", ");
        let arguments = [
            ("name", declaration.name.clone()),
            ("types", types),
            ("type", declaration.value_type.spelling().to_owned()),
        ];
        writeln!(
            stderr,
            "{}",
            messages.format(MsgId::CliUpgradeDisagreement, arguments)
        )?;
    }
    if upgrade.upgraded > 0 {
        let message = if report.dry_run {
            MsgId::CliUpgradeWouldMove
        } else {
            MsgId::CliUpgradeMoved
        };
        writeln!(
            stderr,
            "{}",
            messages.format(message, [("count", UiArg::from(upgrade.upgraded))])
        )?;
    }
    held(upgrade, stderr, messages)?;
    Ok(true)
}

fn held(
    upgrade: &InputsUpgrade,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    for span in &upgrade.retained_plural_metadata {
        let location = format!("{}:{}", span.file, span.start.line());
        writeln!(
            stderr,
            "{}",
            messages.format(MsgId::CliUpgradeHeldMetadata, [("location", location)])
        )?;
    }
    let mut undeclared = false;
    for held in &upgrade.held {
        let location = format!("{}:{}", held.document, held.line);
        let line = match &held.reason {
            HoldReason::Undeclared(inputs) => {
                undeclared = true;
                let inputs = inputs
                    .iter()
                    .map(|(name, value_type)| format!("`{name}` ({})", value_type.spelling()))
                    .collect::<Vec<_>>()
                    .join(", ");
                messages.format(
                    MsgId::CliUpgradeHeldUndeclared,
                    [("location", location), ("inputs", inputs)],
                )
            }
            HoldReason::CountShownBesideOtherCount { placeholder } => messages.format(
                MsgId::CliUpgradeHeldCount,
                [("location", location), ("placeholder", placeholder.clone())],
            ),
            HoldReason::PluralInputNotInt { input, declared } => messages.format(
                MsgId::CliUpgradeHeldPlural,
                [
                    ("location", location),
                    ("input", input.clone()),
                    ("type", declared.spelling().to_owned()),
                ],
            ),
        };
        writeln!(stderr, "{line}")?;
    }
    if undeclared {
        report_note(
            stderr,
            messages,
            &messages.text(MsgId::CliUpgradeDeclareHint),
        )?;
    }
    Ok(())
}
