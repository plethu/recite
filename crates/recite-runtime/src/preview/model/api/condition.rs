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

    pub(crate) fn from_query(query: crate::ConditionQuery<'_>) -> Self {
        Self {
            function: query.function().to_owned(),
            arguments: query
                .arguments()
                .iter()
                .map(DialogueArgument::from)
                .collect(),
            expected_type: query.expected_type(),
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
