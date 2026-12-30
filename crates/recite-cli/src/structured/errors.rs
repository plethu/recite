use recite_compiler::authoring::PromptSite;
use recite_core::{ChoiceId, SourceSpan};
use serde::Serialize;

pub(crate) use recite_protocol::{ErrorCategory, ErrorCode, ErrorOperation};
pub(crate) type StructuredError = recite_protocol::StructuredError<ErrorDetails>;

#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(strum::EnumDiscriminants),
    strum_discriminants(derive(strum::EnumIter))
)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ErrorDetails {
    FixtureChoice {
        choice: String,
        prompt_keys: Vec<String>,
    },
    FixtureChoiceIndex {
        index: usize,
        choice_count: usize,
        prompt_keys: Vec<String>,
    },
    AmbiguousFixture {
        block: String,
        prompt_count: usize,
    },
    MissingFixtureChoice {
        prompt_keys: Vec<String>,
    },
    FixtureConditionValuesUsedUp {
        query: String,
        listed: usize,
    },
    FixtureChoicesUsedUp {
        key: String,
        listed: usize,
    },
    FixtureReplyNotOffered {
        prompt: PromptDetails,
        reply: String,
        offered_at: Option<LineDetails>,
    },
    FixtureReplyUnavailable {
        prompt: PromptDetails,
        reply: String,
    },
    FixtureRepliesUsedUp {
        prompt: PromptDetails,
        listed: usize,
    },
    FixtureRepliesLeftOver {
        replies: Vec<String>,
    },
    BlockingEffect {
        effect: String,
    },
    Locale {
        field: &'static str,
        locale: String,
    },
    CatalogSpec {
        spec: String,
    },
    Watch {
        kind: &'static str,
    },
    WatchTarget {
        kind: &'static str,
        target: String,
    },
}

#[derive(Serialize)]
pub(crate) struct LineDetails {
    pub(crate) file: String,
    pub(crate) line: u32,
}

impl From<&SourceSpan> for LineDetails {
    fn from(span: &SourceSpan) -> Self {
        Self {
            file: span.file.clone(),
            line: span.start.line(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PromptDetails {
    #[serde(flatten)]
    pub(crate) at: LineDetails,
    pub(crate) choices: Vec<String>,
}

impl From<&PromptSite> for PromptDetails {
    fn from(prompt: &PromptSite) -> Self {
        Self {
            at: LineDetails::from(&prompt.location),
            choices: ids(&prompt.choices),
        }
    }
}

pub(crate) fn ids(choices: &[ChoiceId]) -> Vec<String> {
    choices
        .iter()
        .map(|choice| choice.as_str().to_owned())
        .collect()
}
