//! What the sheet says about a fixture that didn't run through.
use recite_compiler::authoring::{PromptSite, ReplyFailure, RunFailure, RunOutcome};
use recite_core::{ChoiceId, SourceSpan};

use super::joined;

/// Why a fixture could not run, as a sentence.
pub fn not_run_note(fixture: &str, problem: impl std::fmt::Display) -> String {
    format!("{fixture} did not run: {problem}.")
}

/// What was wrong with a fixture's run, as a label and a sentence; nothing when it ran through.
pub fn run_note(fixture: &str, outcome: &RunOutcome) -> Option<(&'static str, String)> {
    let why = match outcome {
        RunOutcome::Completed => return None,
        RunOutcome::StoppedAtLimit { limit } => format!(
            "stopped after {} steps without reaching the end; check whether its choices lead \
             round a loop",
            grouped(*limit)
        ),
        RunOutcome::Failed(RunFailure::MissingCondition { query }) => {
            format!("stopped: it has no [conditions] value for {query}")
        }
        RunOutcome::Failed(RunFailure::ConditionValuesUsedUp { query, listed }) => format!(
            "stopped: condition {query} was checked again, but the fixture's [conditions] lists only \
             {} for it; add a value for each check",
            counted(*listed, "value")
        ),
        RunOutcome::Failed(RunFailure::Reply(failure)) if outcome.reached_end() => {
            return Some((
                "Replies left over",
                format!("{fixture} {}.", reply_note(failure)),
            ));
        }
        RunOutcome::Failed(RunFailure::Reply(failure)) => reply_note(failure),
        RunOutcome::Failed(RunFailure::ChoicesUsedUp { key, listed }) => format!(
            "stopped: prompt {key} was reached again, but the fixture's [choices] lists only {} for \
             it; add a choice for each visit",
            counted(*listed, "choice")
        ),
        RunOutcome::Failed(RunFailure::MissingChoice { prompt_keys }) => format!(
            "stopped: it has no [choices] entry for {}",
            prompt_keys.join(", ")
        ),
        RunOutcome::Failed(RunFailure::UnacknowledgedEffect { effect }) => format!(
            "stopped at the blocking effect {effect}; set [effects] auto_ack_blocking to go on"
        ),
        RunOutcome::Failed(RunFailure::Error { message }) => format!("failed: {message}"),
    };
    Some((
        "Stopped early",
        format!("{fixture} {why}. Items it would have reached may be listed as not reached."),
    ))
}

/// What went wrong with the fixture's replies, to follow the fixture's name.
fn reply_note(failure: &ReplyFailure) -> String {
    match failure {
        ReplyFailure::NotOffered {
            prompt,
            reply,
            offered_at,
        } => {
            let owner = match offered_at {
                Some(span) if span.file == prompt.location.file => {
                    format!("which belongs to the prompt at line {}", span.start.line())
                }
                Some(span) => format!("which belongs to the prompt at {}", place(span)),
                None => "which the dialogue doesn't have".to_owned(),
            };
            format!(
                "stopped: the prompt at {} offers {}, but the fixture lists {reply}, {owner}",
                place(&prompt.location),
                any_of(prompt)
            )
        }
        ReplyFailure::Unavailable { prompt, reply } => format!(
            "stopped: the fixture lists {reply} for the prompt at {}, but it isn't available on \
             this visit",
            place(&prompt.location)
        ),
        ReplyFailure::UsedUp { prompt, listed: 0 } => format!(
            "stopped: the fixture has no reply left for the prompt at {}; add {}",
            place(&prompt.location),
            any_of(prompt)
        ),
        ReplyFailure::UsedUp { prompt, listed } => format!(
            "stopped: the prompt at {} was reached again, but the fixture lists only {} for it; \
             add {}",
            place(&prompt.location),
            match listed {
                1 => "1 reply".to_owned(),
                listed => format!("{} replies", grouped(*listed)),
            },
            any_of(prompt)
        ),
        ReplyFailure::LeftOver { replies } => {
            let them = if replies.len() == 1 { "it" } else { "them" };
            format!(
                "reached the end without using {}; remove {them}, or check the replies before {them}",
                joined(&ids(replies), "and")
            )
        }
    }
}

fn place(span: &SourceSpan) -> String {
    format!("line {} of {}", span.start.line(), span.file)
}

fn any_of(prompt: &PromptSite) -> String {
    joined(&ids(&prompt.choices), "or")
}

fn ids(choices: &[ChoiceId]) -> Vec<String> {
    choices.iter().map(ToString::to_string).collect()
}

/// A count with its thousands grouped, as 10,000.
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `count` of `noun`, as "1 value" or "2 values".
fn counted(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        count => format!("{} {noun}s", grouped(count)),
    }
}
