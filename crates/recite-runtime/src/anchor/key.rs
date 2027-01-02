//! Revision-independent keys for compiled statements.
//!
//! The borrowed key types serialize exactly like their owned snapshot
//! counterparts in [`crate::snapshot`], so encoding a save does not copy
//! compiled rows.

use recite_core::{
    ast::EffectMode,
    compiled::{
        ChoiceRange, CompiledDivertTarget, LineIndex, StatementIndex,
        views::{ChoiceView, Rows, StatementKindView},
    },
};
use serde::{
    Serialize, Serializer,
    ser::{Error, SerializeSeq},
};

use crate::DialogueError;
use crate::traversal::AssetView;

use super::digest::{Digest, arguments_digest, call_digest, condition_digest};

/// How a statement is recognised in another revision of the same project.
pub(crate) enum StatementKey<'a> {
    /// Lines and prompts carry authored IDs that stay stable across edits.
    Landmark(Landmark<'a>),
    /// Other statements are recognised by what they do.
    Signature(Signature<'a>),
}

/// Mirrors [`DialogueLandmarkSnapshot`](crate::snapshot::DialogueLandmarkSnapshot).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Landmark<'a> {
    Line {
        id: &'a str,
    },
    Prompt {
        line: Option<&'a str>,
        #[serde(serialize_with = "choice_ids")]
        choices: Rows<'a, ChoiceView<'a>>,
    },
}

/// Mirrors [`DialogueStatementSignatureSnapshot`](crate::snapshot::DialogueStatementSignatureSnapshot).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Signature<'a> {
    Divert {
        target: Option<&'a str>,
    },
    End,
    If {
        #[serde(serialize_with = "digest")]
        condition: Digest,
    },
    Match {
        #[serde(serialize_with = "digest")]
        scrutinee: Digest,
    },
    Effect {
        #[serde(serialize_with = "effect_mode")]
        mode: EffectMode,
        function: &'a str,
        #[serde(serialize_with = "digest")]
        arguments: Digest,
    },
}

/// The statement's landmark, or none when it is recognised by what it does. Cheaper than
/// [`statement_key`] for that, since it digests nothing.
pub(crate) fn statement_landmark(
    asset: AssetView<'_>,
    index: StatementIndex,
) -> Result<Option<Landmark<'_>>, DialogueError> {
    Ok(match &asset.statement_at(index)?.kind {
        StatementKindView::Line(line) => Some(line_landmark(asset, *line)?),
        StatementKindView::Prompt { line, choices } => {
            Some(prompt_landmark(asset, *line, *choices)?)
        }
        _ => None,
    })
}

fn line_landmark(asset: AssetView<'_>, line: LineIndex) -> Result<Landmark<'_>, DialogueError> {
    Ok(Landmark::Line {
        id: asset.line_at(line)?.id,
    })
}

fn prompt_landmark(
    asset: AssetView<'_>,
    line: Option<LineIndex>,
    choices: ChoiceRange,
) -> Result<Landmark<'_>, DialogueError> {
    Ok(Landmark::Prompt {
        line: line
            .map(|line| asset.line_at(line).map(|line| line.id))
            .transpose()?,
        choices: asset.choices(choices)?,
    })
}

pub(crate) fn statement_key(
    asset: AssetView<'_>,
    index: StatementIndex,
) -> Result<StatementKey<'_>, DialogueError> {
    let statement = asset.statement_at(index)?;
    Ok(match &statement.kind {
        StatementKindView::Line(line) => StatementKey::Landmark(line_landmark(asset, *line)?),
        StatementKindView::Prompt { line, choices } => {
            StatementKey::Landmark(prompt_landmark(asset, *line, *choices)?)
        }
        StatementKindView::Divert(target) => StatementKey::Signature(Signature::Divert {
            target: match target {
                CompiledDivertTarget::Block(block) => Some(asset.block_at(*block)?.id),
                CompiledDivertTarget::End => None,
            },
        }),
        StatementKindView::End => StatementKey::Signature(Signature::End),
        StatementKindView::If { condition, .. } => StatementKey::Signature(Signature::If {
            condition: condition_digest(*condition)?,
        }),
        StatementKindView::Match { scrutinee, .. } => StatementKey::Signature(Signature::Match {
            scrutinee: call_digest(scrutinee.function, scrutinee.args)?,
        }),
        StatementKindView::Effect(effect) => {
            let effect = asset.effect_at(*effect)?;
            StatementKey::Signature(Signature::Effect {
                mode: effect.mode,
                function: effect.function,
                arguments: arguments_digest(effect.args)?,
            })
        }
    })
}

/// Serializes like [`DialogueEffectModeSnapshot`](crate::snapshot::DialogueEffectModeSnapshot):
/// a unit variant named by the canonical spelling. The session serialization
/// test `effects_of_every_mode_in_the_resume_anchor_keep_the_owned_encoding`
/// compares both encodings byte for byte.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's serialize_with hands the field over by reference"
)]
fn effect_mode<S: Serializer>(mode: &EffectMode, serializer: S) -> Result<S::Ok, S::Error> {
    let index = match mode {
        EffectMode::Deferred => 0,
        EffectMode::Immediate => 1,
        EffectMode::Blocking => 2,
    };
    serializer.serialize_unit_variant("DialogueEffectModeSnapshot", index, mode.as_str())
}

fn choice_ids<S: Serializer>(
    choices: &Rows<'_, ChoiceView<'_>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut entries = serializer.serialize_seq(Some(choices.len()))?;
    for choice in choices.iter() {
        entries.serialize_element(choice.map_err(S::Error::custom)?.id)?;
    }
    entries.end()
}

fn digest<S: Serializer>(digest: &Digest, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(digest.as_bytes())
}
