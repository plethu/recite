use recite_core::BlockId;

use crate::{ConditionValue, DialogueArgument};

use super::prompt::PreviewPromptIdentity;
use super::{ConditionAnswer, PreviewConditionRequestId};

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewConditionRequest {
    pub(crate) id: PreviewConditionRequestId,
    pub(crate) block: BlockId,
    pub(crate) prompt: Option<PreviewPromptIdentity>,
    pub(crate) query: PreviewConditionQuery,
}

impl PreviewConditionRequest {
    #[must_use]
    pub fn id(&self) -> PreviewConditionRequestId {
        self.id
    }

    #[must_use]
    pub fn block(&self) -> &BlockId {
        &self.block
    }

    #[must_use]
    pub fn prompt(&self) -> Option<&PreviewPromptIdentity> {
        self.prompt.as_ref()
    }

    #[must_use]
    pub fn query(&self) -> &PreviewConditionQuery {
        &self.query
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewConditionQuery {
    pub(crate) function: String,
    pub(crate) arguments: Vec<DialogueArgument>,
    pub(crate) expected_type: crate::ConditionExpectedType,
    pub(crate) enum_variants: Vec<String>,
    pub(crate) accepts_other_variants: bool,
}

impl PreviewConditionQuery {
    #[must_use]
    pub fn function(&self) -> &str {
        &self.function
    }

    #[must_use]
    pub fn arguments(&self) -> &[DialogueArgument] {
        &self.arguments
    }

    #[must_use]
    pub fn expected_type(&self) -> crate::ConditionExpectedType {
        self.expected_type
    }

    /// Variants the dialogue's `:case` arms name, in source order. Empty for a boolean query.
    pub fn enum_variants(&self) -> impl Iterator<Item = &str> {
        self.enum_variants.iter().map(String::as_str)
    }

    /// Whether a `:case _` arm takes any variant [`Self::enum_variants`] does not name.
    #[must_use]
    pub fn accepts_other_variants(&self) -> bool {
        self.accepts_other_variants
    }

    pub(crate) fn from_query(query: crate::ConditionQuery<'_>) -> Self {
        Self {
            function: query.function().to_owned(),
            arguments: query
                .arguments()
                .iter()
                .map(DialogueArgument::from)
                .collect(),
            expected_type: query.expected_type(),
            enum_variants: query.enum_variants().map(str::to_owned).collect(),
            accepts_other_variants: query.accepts_other_variants(),
        }
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewConditionResult {
    Value(ConditionValue),
    Failed { reason: String },
}

impl PreviewConditionResult {
    #[must_use]
    pub fn from_answer(answer: &ConditionAnswer) -> Self {
        match answer {
            ConditionAnswer::Value(value) => Self::Value(value.clone()),
            ConditionAnswer::Failed { reason } => Self::Failed {
                reason: reason.clone(),
            },
        }
    }
}
