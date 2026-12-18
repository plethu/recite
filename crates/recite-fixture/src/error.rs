use std::io;
use std::path::PathBuf;

use recite_core::CoreValueError;
use recite_runtime::DialogueError;
use recite_runtime::preview::PreviewError;

#[derive(Debug, thiserror::Error)]
pub enum FixtureLoadError {
    #[error("failed to read {}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to parse fixture {}: {source}", path.display())]
    Toml {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
}

/// Why a fixture run could not reach the end of the scene.
#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    #[error("fixture is missing condition `{query}`")]
    MissingCondition { function: String, query: String },
    #[error(
        "condition `{query}` was checked again, but the fixture's [conditions] lists only {} for it",
        counted(*.answers, "value")
    )]
    ConditionAnswersUsedUp { query: String, answers: usize },
    #[error(
        "prompt `{key}` was reached again, but the fixture's [choices] lists only {} for it",
        counted(*.answers, "choice")
    )]
    ChoiceAnswersUsedUp { key: String, answers: usize },
    #[error(
        "fixture has no answer for this prompt; add a [choices] entry keyed by {}, whose value is the ID of the choice to take",
        prompt_keys.join(" or ")
    )]
    MissingChoice { prompt_keys: Vec<String> },
    #[error(
        "fixture block choice `{block}` is ambiguous: the block contains {prompt_count} prompts; use a line ID"
    )]
    AmbiguousChoice { block: String, prompt_count: usize },
    #[error("fixture choice `{choice}` is not in prompt {}", prompt_keys.join("|"))]
    ChoiceNotInPrompt {
        choice: String,
        prompt_keys: Vec<String>,
    },
    #[error(
        "fixture choice index {index} is out of range for prompt {} with {choice_count} choices; indexes are 1-based",
        prompt_keys.join("|")
    )]
    ChoiceIndexOutOfRange {
        index: usize,
        choice_count: usize,
        prompt_keys: Vec<String>,
    },
    #[error(transparent)]
    InvalidChoiceId(#[from] CoreValueError),
    #[error(
        "blocking effect `{effect}` requires [effects].auto_ack_blocking = true in the fixture"
    )]
    UnacknowledgedEffect { effect: String },
    #[error("malformed compiled asset: {reason}")]
    MalformedAsset { reason: String },
    /// The scene could not start.
    #[error(transparent)]
    Runtime(#[from] DialogueError),
    #[error(transparent)]
    Preview(#[from] PreviewError),
}

/// `count` of `noun`, as "1 value" or "2 values".
fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
