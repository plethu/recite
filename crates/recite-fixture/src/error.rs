use std::io;
use std::path::PathBuf;

use recite_compiler::authoring::ReplyFailure;
use recite_core::diagnostic_contracts::{arguments, project};
use recite_core::{CoreValueError, Diagnostic, SourceLineIndex, SourcePosition, SourceSpan};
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

impl FixtureLoadError {
    /// The error as a diagnostic on `file`, whose text is `source`.
    #[must_use]
    pub fn diagnostic(&self, file: &str, source: &str) -> Diagnostic {
        let (detail, at) = match self {
            Self::Read { source, .. } => (source.to_string(), None),
            Self::Toml { source: error, .. } => (error.message().to_owned(), error.span()),
        };
        let lines = SourceLineIndex::new(source);
        let start = at
            .and_then(|at| lines.position_for_byte_offset(at.start))
            .unwrap_or(SourcePosition::START);
        project::MALFORMED_FIXTURE.error(
            format!("the fixture can't be read: {detail}"),
            SourceSpan::point(file.to_owned(), start),
            arguments::Detail { detail },
        )
    }
}

/// Why a fixture run could not reach the end of the scene.
#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    #[error("fixture is missing condition `{query}`")]
    MissingCondition { function: String, query: String },
    #[error(
        "condition `{query}` was checked again, but the fixture's [conditions] lists only {} for it",
        counted(*.listed, "value")
    )]
    ConditionValuesUsedUp { query: String, listed: usize },
    #[error("{0}")]
    Reply(Box<ReplyFailure>),
    #[error(
        "prompt `{key}` was reached again, but the fixture's [choices] lists only {} for it",
        counted(*.listed, "choice")
    )]
    ChoicesUsedUp { key: String, listed: usize },
    #[error(
        "fixture has no choice for this prompt; add a [choices] entry keyed by {}, whose value is the ID of the choice to take",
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

impl From<ReplyFailure> for FixtureError {
    fn from(failure: ReplyFailure) -> Self {
        Self::Reply(Box::new(failure))
    }
}

/// `count` of `noun`, as "1 value" or "2 values".
fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
