//! The JSON form of one coverage report.

use recite_compiler::authoring::{
    COVERAGE_REPORT_VERSION, CoverageCounts, CoverageItem, CoverageKind, CoverageReport,
    CoverageState, ReplyFailure, RunFailure, RunOutcome, ScenePaths, UnmetReason, UnmetRequirement,
};
use recite_core::DiagnosticRecord;
use recite_core::compiled::{ContentFingerprint, SchemaFingerprint};
use serde_json::{Value, json};

use crate::structured::errors::{LineDetails, PromptDetails, ids};

pub(super) fn json(
    report: &CoverageReport,
    paths: &ScenePaths<'_, '_>,
    findings: &[DiagnosticRecord],
    unmet: Option<&[UnmetRequirement]>,
) -> Value {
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
        "items": report.items().iter().map(|item| {
            item_json(item, paths.reaches(&item.unit), &fixture)
        }).collect::<Vec<_>>(),
        "diagnostics": findings,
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

fn item_json(item: &CoverageItem, reachable: bool, fixture: &dyn Fn(&usize) -> String) -> Value {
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
        "reachable": reachable || item.state == CoverageState::Visited,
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
