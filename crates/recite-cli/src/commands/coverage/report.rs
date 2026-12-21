//! Text and JSON renderings of one coverage report.

use std::io::Write;
use std::path::Path;

use recite_compiler::authoring::{
    COVERAGE_REPORT_VERSION, CoverageCounts, CoverageItem, CoverageKind, CoverageReport,
    CoverageState, CoverageUnit, ReplyFailure, RunFailure, RunOutcome, UnmetReason,
    UnmetRequirement,
};
use recite_core::SourceSpan;
use recite_core::compiled::{ContentFingerprint, SchemaFingerprint};
use recite_ui::UiArg;
use serde_json::{Value, json};

use crate::error::{CliError, reply_failure_text};
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};
use crate::structured::errors::{LineDetails, PromptDetails, ids};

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

    let mut unvisited = report
        .items()
        .iter()
        .filter(|item| item.state != CoverageState::Visited)
        .peekable();
    if unvisited.peek().is_some() {
        writeln!(stdout)?;
        writeln!(
            stdout,
            "{}",
            messages.text(MsgId::CliCoverageUnobservedHeading)
        )?;
    }
    for item in unvisited {
        let message = match item.state {
            CoverageState::OfferedOnly => MsgId::CliCoverageItemOffered,
            CoverageState::Visited | CoverageState::Unobserved => MsgId::CliCoverageItem,
        };
        writeln!(
            stdout,
            "{}",
            messages.format(
                message,
                [
                    ("kind", kind_text(messages, &item.unit)),
                    ("key", key_text(&item.unit)),
                    ("location", location_text(&item.location)),
                ],
            )
        )?;
    }

    match unmet {
        Some(unmet) if !unmet.is_empty() => write_unmet(stdout, messages, &fixture, unmet),
        _ => Ok(()),
    }
}

fn write_unmet(
    stdout: &mut dyn Write,
    messages: &Messages,
    fixture: &dyn Fn(usize) -> String,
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

fn kind_text(messages: &Messages, unit: &CoverageUnit) -> String {
    messages.text(match unit.kind() {
        CoverageKind::Block => MsgId::CliCoverageKindBlock,
        CoverageKind::Line => MsgId::CliCoverageKindLine,
        CoverageKind::Choice => MsgId::CliCoverageKindChoice,
        CoverageKind::Arm => MsgId::CliCoverageKindArm,
    })
}

fn key_text(unit: &CoverageUnit) -> String {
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

pub(super) fn json(report: &CoverageReport, unmet: Option<&[UnmetRequirement]>) -> Value {
    let identity = report.identity();
    let fixture = |index: &usize| identity.fixtures[*index].path.clone();
    let mut document = json!({
        "version": COVERAGE_REPORT_VERSION,
        "identity": {
            "asset_id": identity.asset_id,
            "asset_fingerprint": fingerprint_json(&identity.asset_fingerprint),
            "schema_fingerprint": match &identity.schema_fingerprint {
                SchemaFingerprint::Fingerprint(fingerprint) => fingerprint_json(fingerprint),
                SchemaFingerprint::NoSchema => Value::Null,
            },
            "entry_block": identity.entry_block.as_str(),
            "fixtures": identity.fixtures.iter().map(|fixture| json!({
                "path": fixture.path,
                "fingerprint": fingerprint_json(&fixture.fingerprint),
                "locale": fixture.locale,
                "catalogues": fixture.catalogues.iter().map(|catalogue| json!({
                    "path": catalogue.path,
                    "fingerprint": fingerprint_json(&catalogue.fingerprint),
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        },
        "complete": report.is_complete(),
        "runs": report.runs().enumerate().map(|(index, (outcome, steps))| {
            run_json(&fixture(&index), steps, outcome)
        }).collect::<Vec<_>>(),
        "arm_keys": "source_location",
        "counts": {
            "blocks": counts_json(report.counts(CoverageKind::Block)),
            "lines": counts_json(report.counts(CoverageKind::Line)),
            "choices": counts_json(report.counts(CoverageKind::Choice)),
            "arms": counts_json(report.counts(CoverageKind::Arm)),
        },
        "items": report.items().iter().map(|item| item_json(item, &fixture)).collect::<Vec<_>>(),
    });
    if let Some(unmet) = unmet {
        document["unmet"] = unmet
            .iter()
            .map(|requirement| {
                let mut value = json!({
                    "kind": kind_key(requirement.unit.kind()),
                    "key": requirement.unit.key(),
                });
                match &requirement.reason {
                    UnmetReason::NotInDialogue => value["reason"] = json!("not_in_dialogue"),
                    UnmetReason::NotVisited {
                        state,
                        entered_block_by,
                    } => {
                        value["reason"] = json!(state_key(*state));
                        value["entered_block_by"] =
                            json!(entered_block_by.iter().map(fixture).collect::<Vec<_>>());
                    }
                }
                value
            })
            .collect();
    }
    document
}

fn item_json(item: &CoverageItem, fixture: &dyn Fn(&usize) -> String) -> Value {
    json!({
        "kind": kind_key(item.unit.kind()),
        "key": item.unit.key(),
        "block": item.block.as_str(),
        "location": {
            "file": item.location.file,
            "line": item.location.start.line(),
            "column": item.location.start.column(),
        },
        "state": state_key(item.state),
        "observed_by": item.observed_by.iter().map(fixture).collect::<Vec<_>>(),
    })
}

fn run_json(fixture: &str, steps: usize, outcome: &RunOutcome) -> Value {
    let mut run = json!({ "fixture": fixture, "steps": steps });
    match outcome {
        RunOutcome::Completed => run["outcome"] = json!("completed"),
        RunOutcome::StoppedAtLimit { limit } => {
            run["outcome"] = json!("stopped_at_limit");
            run["limit"] = json!(limit);
        }
        RunOutcome::Failed(failure) => {
            run["outcome"] = json!("failed");
            run["failure"] = match failure {
                RunFailure::MissingCondition { query } => {
                    json!({ "kind": "missing_condition", "query": query })
                }
                RunFailure::ConditionValuesUsedUp { query, listed } => {
                    json!({ "kind": "condition_values_used_up", "query": query, "listed": listed })
                }
                RunFailure::Reply(failure) => reply_json(failure),
                RunFailure::MissingChoice { prompt_keys } => {
                    json!({ "kind": "missing_choice", "prompt_keys": prompt_keys })
                }
                RunFailure::ChoicesUsedUp { key, listed } => {
                    json!({ "kind": "choices_used_up", "key": key, "listed": listed })
                }
                RunFailure::UnacknowledgedEffect { effect } => {
                    json!({ "kind": "unacknowledged_effect", "effect": effect })
                }
                RunFailure::Error { message } => json!({ "kind": "error", "message": message }),
            };
        }
    }
    run
}

fn reply_json(failure: &ReplyFailure) -> Value {
    match failure {
        ReplyFailure::NotOffered {
            prompt,
            reply,
            offered_at,
        } => json!({
            "kind": "reply_not_offered",
            "prompt": PromptDetails::from(prompt),
            "reply": reply.as_str(),
            "offered_at": offered_at.as_ref().map(LineDetails::from),
        }),
        ReplyFailure::Unavailable { prompt, reply } => json!({
            "kind": "reply_unavailable",
            "prompt": PromptDetails::from(prompt),
            "reply": reply.as_str(),
        }),
        ReplyFailure::UsedUp { prompt, listed } => json!({
            "kind": "replies_used_up",
            "prompt": PromptDetails::from(prompt),
            "listed": listed,
        }),
        ReplyFailure::LeftOver { replies } => json!({
            "kind": "replies_left_over",
            "replies": ids(replies),
        }),
    }
}

fn counts_json(counts: CoverageCounts) -> Value {
    json!({
        "total": counts.total,
        "visited": counts.visited,
        "offered_only": counts.offered_only,
    })
}

fn fingerprint_json(fingerprint: &ContentFingerprint) -> Value {
    json!({
        "algorithm": fingerprint.algorithm().as_str(),
        "value": hex::encode(fingerprint.digest().as_bytes()),
    })
}

fn kind_key(kind: CoverageKind) -> &'static str {
    match kind {
        CoverageKind::Block => "block",
        CoverageKind::Line => "line",
        CoverageKind::Choice => "choice",
        CoverageKind::Arm => "arm",
    }
}

fn state_key(state: CoverageState) -> &'static str {
    match state {
        CoverageState::Visited => "visited",
        CoverageState::OfferedOnly => "offered_only",
        CoverageState::Unobserved => "unobserved",
    }
}
