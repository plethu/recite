use std::collections::BTreeMap;

use recite_core::compiled::{CompiledDialogue, CompiledStatementKind, StatementRange};
use recite_core::{BlockId, ChoiceId};
use recite_runtime::DialogueChoice;
use recite_runtime::preview::{PreviewPrompt, PreviewPromptIdentity};

use crate::error::FixtureError;
use crate::fixture::{FixtureChoice, RuntimeFixture};
use crate::turns::Turns;

/// How many prompts each block holds, which decides whether a block ID may key its prompt's
/// `[choices]` entry.
#[derive(Debug)]
pub struct PromptCardinality {
    by_block: BTreeMap<String, usize>,
}

impl PromptCardinality {
    pub fn new(asset: &CompiledDialogue) -> Result<Self, FixtureError> {
        let mut by_block = BTreeMap::new();
        for block in &asset.blocks {
            by_block.insert(
                block.id.as_str().to_owned(),
                count_prompts_in_range(asset, block.statements)?,
            );
        }
        Ok(Self { by_block })
    }

    fn for_block(&self, block: &BlockId) -> usize {
        self.by_block.get(block.as_str()).copied().unwrap_or(0)
    }

    /// The `[choices]` keys that select at this prompt: its line ID, then its block ID when the
    /// block has no other prompt.
    #[must_use]
    pub fn fixture_keys(&self, identity: &PreviewPromptIdentity) -> Vec<String> {
        let mut keys = identity
            .line()
            .map(|line| vec![line.as_str().to_owned()])
            .unwrap_or_default();
        if self.for_block(identity.block()) == 1 {
            keys.push(identity.block().as_str().to_owned());
        }
        keys
    }
}

pub(crate) fn select_fixture_choice(
    fixture: &RuntimeFixture,
    prompt: &PreviewPrompt,
    cardinality: &PromptCardinality,
    turns: &mut Turns,
) -> Result<ChoiceId, FixtureError> {
    let identity = prompt.identity();
    let block = identity.block().as_str();
    let block_prompt_count = cardinality.for_block(identity.block());
    let prompt_keys = || cardinality.fixture_keys(identity);
    let by_line = identity.line().and_then(|line| {
        let key = line.as_str();
        Some((key, fixture.choices.get(key)?))
    });
    let (key, answers) = match by_line {
        Some(found) => found,
        None if block_prompt_count == 1 => {
            let answers =
                fixture
                    .choices
                    .get(block)
                    .ok_or_else(|| FixtureError::MissingChoice {
                        prompt_keys: prompt_keys(),
                    })?;
            (block, answers)
        }
        None if fixture.choices.contains_key(block) => {
            return Err(FixtureError::AmbiguousChoice {
                block: block.to_owned(),
                prompt_count: block_prompt_count,
            });
        }
        None => {
            return Err(FixtureError::MissingChoice {
                prompt_keys: prompt_keys(),
            });
        }
    };
    let selection =
        turns
            .next(key, answers)
            .map_err(|answers| FixtureError::ChoiceAnswersUsedUp {
                key: key.to_owned(),
                answers,
            })?;
    choice_from(selection, prompt.choices(), prompt_keys)
}

fn choice_from(
    selection: &FixtureChoice,
    choices: &[DialogueChoice],
    prompt_keys: impl FnOnce() -> Vec<String>,
) -> Result<ChoiceId, FixtureError> {
    match selection {
        FixtureChoice::Id(choice_id) => {
            let choice = ChoiceId::new(choice_id.clone())?;
            if !choices.iter().any(|candidate| candidate.id == choice) {
                return Err(FixtureError::ChoiceNotInPrompt {
                    choice: choice_id.clone(),
                    prompt_keys: prompt_keys(),
                });
            }
            Ok(choice)
        }
        FixtureChoice::Index(index) => match index.checked_sub(1).and_then(|at| choices.get(at)) {
            Some(choice) => Ok(choice.id.clone()),
            None => Err(FixtureError::ChoiceIndexOutOfRange {
                index: *index,
                choice_count: choices.len(),
                prompt_keys: prompt_keys(),
            }),
        },
    }
}

fn count_prompts_in_range(
    asset: &CompiledDialogue,
    range: StatementRange,
) -> Result<usize, FixtureError> {
    let start = range.start.as_u32();
    let end = start
        .checked_add(range.len)
        .ok_or_else(|| malformed("statement range overflows".to_owned()))?;
    let mut count = 0;
    for index in start..end {
        let statement = asset
            .statements
            .get(index as usize)
            .ok_or_else(|| malformed(format!("statement index {index} is out of bounds")))?;
        count += match &statement.kind {
            CompiledStatementKind::Prompt { .. } => 1,
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                count_prompts_in_range(asset, *then_statements)?
                    + count_prompts_in_range(asset, *else_statements)?
            }
            CompiledStatementKind::Match { arms, .. } => {
                let arm_start = arms.start.as_u32();
                let arm_end = arm_start
                    .checked_add(arms.len)
                    .ok_or_else(|| malformed("match arm range overflows".to_owned()))?;
                let mut nested = 0;
                for arm_index in arm_start..arm_end {
                    let arm = asset.match_arms.get(arm_index as usize).ok_or_else(|| {
                        malformed(format!("match arm index {arm_index} is out of bounds"))
                    })?;
                    nested += count_prompts_in_range(asset, arm.statements)?;
                }
                nested
            }
            CompiledStatementKind::Line(_)
            | CompiledStatementKind::Divert(_)
            | CompiledStatementKind::Effect(_)
            | CompiledStatementKind::End => 0,
        };
    }
    Ok(count)
}

fn malformed(reason: String) -> FixtureError {
    FixtureError::MalformedAsset { reason }
}
