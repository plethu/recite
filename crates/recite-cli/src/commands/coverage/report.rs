//! The readable form of one coverage report.

use std::io::Write;
use std::path::Path;

use recite_compiler::authoring::{
    CoverageItem, CoverageKind, CoverageReport, CoverageState, CoverageUnit, RunFailure,
    RunOutcome, ScenePaths, UnmetReason, UnmetRequirement,
};
use recite_core::SourceSpan;
use recite_ui::UiArg;

use crate::error::{CliError, reply_failure_text};
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

const KINDS: [(CoverageKind, MsgId); 4] = [
    (CoverageKind::Block, MsgId::CliCoverageBlocks),
    (CoverageKind::Line, MsgId::CliCoverageLines),
    (CoverageKind::Choice, MsgId::CliCoverageChoices),
    (CoverageKind::Arm, MsgId::CliCoverageArms),
];

pub(super) fn write_text(
    stdout: &mut dyn Write,
    messages: &Messages,
    asset: &Path,
    report: &CoverageReport,
    paths: &ScenePaths<'_>,
    unmet: Option<&[UnmetRequirement]>,
) -> Result<(), CliError> {
    let identity = report.identity();
    let fixture = |index: usize| identity.fixtures[index].path.clone();
    writeln!(
        stdout,
        "{}",
        messages.format(
            MsgId::CliCoverageSummary,
            [
                ("asset", UiArg::from(display_path(asset))),
                ("fixtures", UiArg::from(identity.fixtures.len())),
                ("block", UiArg::from(identity.entry_block.to_string())),
            ],
        )
    )?;
    for (index, (outcome, steps)) in report.runs().enumerate() {
        writeln!(
            stdout,
            "{}",
            run_text(messages, fixture(index), outcome, steps)
        )?;
    }
    if !report.runs().all(|(outcome, _)| outcome.reached_end()) {
        writeln!(stdout, "{}", messages.text(MsgId::CliCoveragePartial))?;
    }
    for (kind, message) in KINDS {
        let counts = report.counts(kind);
        let mut args = vec![
            ("visited", UiArg::from(counts.visited)),
            ("total", UiArg::from(counts.total)),
        ];
        if kind == CoverageKind::Choice {
            args.push(("offered", UiArg::from(counts.offered_only)));
        }
        writeln!(stdout, "{}", messages.format(message, args))?;
    }

    let (unobserved, unreachable) = report
        .items()
        .iter()
        .filter(|item| item.state != CoverageState::Visited)
        .partition::<Vec<_>, _>(|item| paths.reaches(&item.unit));
    write_items(
        stdout,
        messages,
        &messages.text(MsgId::CliCoverageUnobservedHeading),
        unobserved.into_iter().map(|item| {
            let message = match item.state {
                CoverageState::OfferedOnly => MsgId::CliCoverageItemOffered,
                CoverageState::Visited | CoverageState::Unobserved => MsgId::CliCoverageItem,
            };
            (message, item)
        }),
    )?;
    let outermost = unreachable.into_iter().filter_map(|item| {
        if item.unit.kind() == CoverageKind::Block {
            Some((MsgId::CliCoverageUnreachableBlock, item))
        } else {
            paths
                .reaches(&CoverageUnit::Block(item.block.clone()))
                .then_some((MsgId::CliCoverageItem, item))
        }
    });
    write_items(
        stdout,
        messages,
        &messages.format(
            MsgId::CliCoverageUnreachableHeading,
            [("block", identity.entry_block.to_string())],
        ),
        outermost,
    )?;

    match unmet {
        Some(unmet) if !unmet.is_empty() => write_unmet(stdout, messages, &fixture, paths, unmet),
        _ => Ok(()),
    }
}

fn write_items<'a>(
    stdout: &mut dyn Write,
    messages: &Messages,
    heading: &str,
    items: impl IntoIterator<Item = (MsgId, &'a CoverageItem)>,
) -> Result<(), CliError> {
    let mut items = items.into_iter().peekable();
    if items.peek().is_some() {
        writeln!(stdout)?;
        writeln!(stdout, "{heading}")?;
    }
    for (message, item) in items {
        let location = ("location", location_text(&item.location));
        let key = ("key", key_text(&item.unit));
        let line = if message == MsgId::CliCoverageUnreachableBlock {
            messages.format(message, [key, location])
        } else {
            messages.format(
                message,
                [("kind", kind_text(messages, &item.unit)), key, location],
            )
        };
        writeln!(stdout, "{line}")?;
    }
    Ok(())
}

fn write_unmet(
    stdout: &mut dyn Write,
    messages: &Messages,
    fixture: &dyn Fn(usize) -> String,
    paths: &ScenePaths<'_>,
    unmet: &[UnmetRequirement],
) -> Result<(), CliError> {
    writeln!(stdout)?;
    writeln!(stdout, "{}", messages.text(MsgId::CliCoverageUnmetHeading))?;
    for requirement in unmet {
        let unit = [
            ("kind", kind_text(messages, &requirement.unit)),
            ("key", key_text(&requirement.unit)),
        ];
        let line = match &requirement.reason {
            UnmetReason::NotInDialogue => messages.format(MsgId::CliCoverageUnmetUnknown, unit),
            UnmetReason::NotVisited { .. } if !paths.reaches(&requirement.unit) => {
                messages.format(MsgId::CliCoverageUnmetUnreachable, unit)
            }
            UnmetReason::NotVisited {
                entered_block_by, ..
            } if entered_block_by.is_empty() => messages.format(MsgId::CliCoverageUnmetNoRun, unit),
            UnmetReason::NotVisited {
                entered_block_by, ..
            } => {
                let fixtures = entered_block_by
                    .iter()
                    .map(|index| fixture(*index))
                    .collect::<Vec<_>>()
                    .join(", ");
                let [kind, key] = unit;
                messages.format(MsgId::CliCoverageUnmet, [kind, key, ("fixtures", fixtures)])
            }
        };
        writeln!(stdout, "{line}")?;
    }
    Ok(())
}

fn run_text(messages: &Messages, fixture: String, outcome: &RunOutcome, steps: usize) -> String {
    let fixture = ("fixture", UiArg::from(fixture));
    match outcome {
        RunOutcome::Completed => messages.format(
            MsgId::CliCoverageRunCompleted,
            [fixture, ("steps", UiArg::from(steps))],
        ),
        RunOutcome::StoppedAtLimit { limit } => messages.format(
            MsgId::CliCoverageRunStopped,
            [fixture, ("limit", UiArg::from(*limit))],
        ),
        RunOutcome::Failed(RunFailure::MissingCondition { query }) => messages.format(
            MsgId::CliCoverageRunMissingCondition,
            [fixture, ("query", UiArg::from(query.clone()))],
        ),
        RunOutcome::Failed(RunFailure::ConditionValuesUsedUp { query, listed }) => messages.format(
            MsgId::CliCoverageRunConditionValuesUsedUp,
            [
                fixture,
                ("query", UiArg::from(query.clone())),
                ("listed", UiArg::from(*listed)),
            ],
        ),
        RunOutcome::Failed(RunFailure::ChoicesUsedUp { key, listed }) => messages.format(
            MsgId::CliCoverageRunChoicesUsedUp,
            [
                fixture,
                ("key", UiArg::from(key.clone())),
                ("listed", UiArg::from(*listed)),
            ],
        ),
        RunOutcome::Failed(RunFailure::Reply(failure)) => messages.format(
            MsgId::CliCoverageRunReply,
            [
                fixture,
                ("reason", UiArg::from(reply_failure_text(failure, messages))),
            ],
        ),
        RunOutcome::Failed(RunFailure::MissingChoice { prompt_keys }) => messages.format(
            MsgId::CliCoverageRunMissingChoice,
            [
                fixture,
                ("prompt_keys", UiArg::from(prompt_keys.join(", "))),
            ],
        ),
        RunOutcome::Failed(RunFailure::UnacknowledgedEffect { effect }) => messages.format(
            MsgId::CliCoverageRunUnacknowledgedEffect,
            [fixture, ("effect", UiArg::from(effect.clone()))],
        ),
        RunOutcome::Failed(RunFailure::Error { message }) => messages.format(
            MsgId::CliCoverageRunError,
            [fixture, ("message", UiArg::from(message.clone()))],
        ),
    }
}

pub(super) fn kind_text(messages: &Messages, unit: &CoverageUnit) -> String {
    messages.text(match unit.kind() {
        CoverageKind::Block => MsgId::CliCoverageKindBlock,
        CoverageKind::Line => MsgId::CliCoverageKindLine,
        CoverageKind::Choice => MsgId::CliCoverageKindChoice,
        CoverageKind::Arm => MsgId::CliCoverageKindArm,
    })
}

pub(super) fn key_text(unit: &CoverageUnit) -> String {
    match unit {
        CoverageUnit::Line(_) | CoverageUnit::Choice(_) => format!("@{}", unit.key()),
        CoverageUnit::Block(_) | CoverageUnit::Arm(_) => unit.key().to_owned(),
    }
}

fn location_text(location: &SourceSpan) -> String {
    format!(
        "{}:{}:{}",
        location.file,
        location.start.line(),
        location.start.column()
    )
}
