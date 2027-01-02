//! Revision-independent snapshot fields.
//!
//! Table indices identify a position only within the exact compiled payload a
//! session was saved against. These fields identify the same position through
//! authored block, line and choice IDs and statement signatures, so a save can
//! be relocated in a patched asset. Effect requests are stored whole because
//! compiled effect IDs are derived from source positions.

use recite_core::ast::EffectMode;
use serde::{Deserialize, Serialize};

use super::DialogueContentFingerprintSnapshot;
use crate::anchor::{
    BlockDigests, Branch, DIGEST_ALGORITHM, Digest, Landmark, PositionAnchor, ResumeAnchor,
    Signature,
};
use crate::{DialogueArgument, DialogueError};

/// Content and structure digests of the block a session was saved in.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueBlockDigestsSnapshot {
    pub content: DialogueContentFingerprintSnapshot,
    pub structure: DialogueContentFingerprintSnapshot,
}

/// The saved position, from the block's root range to the active range.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueResumeAnchorSnapshot {
    pub frames: Vec<DialogueResumeFrameSnapshot>,
    pub position: DialoguePositionAnchorSnapshot,
}

/// One entered `if` or `match` branch: where traversal resumes in the parent
/// range after the branch completes, and which branch was entered.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueResumeFrameSnapshot {
    pub position: DialoguePositionAnchorSnapshot,
    pub branch: DialogueBranchSnapshot,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueBranchSnapshot {
    Then,
    Else,
    /// A match arm by pattern; `variant` is `None` for the wildcard arm.
    /// `occurrence` distinguishes repeated patterns in source order.
    Arm {
        variant: Option<String>,
        occurrence: u32,
    },
}

/// A position inside one statement range: after the latest statement with an
/// authored ID (`landmark`), followed by the statements in `trail`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialoguePositionAnchorSnapshot {
    pub landmark: Option<DialogueLandmarkSnapshot>,
    pub trail: Vec<DialogueStatementSignatureSnapshot>,
}

/// A statement identified by authored stable IDs.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueLandmarkSnapshot {
    Line {
        id: String,
    },
    Prompt {
        line: Option<String>,
        choices: Vec<String>,
    },
}

/// A statement without an authored ID, identified by its behaviour.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueStatementSignatureSnapshot {
    Divert {
        target: Option<String>,
    },
    End,
    If {
        condition: Vec<u8>,
    },
    Match {
        scrutinee: Vec<u8>,
    },
    Effect {
        mode: DialogueEffectModeSnapshot,
        function: String,
        arguments: Vec<u8>,
    },
}

/// Saved-session spelling of [`EffectMode`].
///
/// Kept separate from [`EffectMode`] because this enum is the session snapshot
/// wire format: its serde representation is a stability boundary that must
/// not change when the language model does.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueEffectModeSnapshot {
    Deferred,
    Immediate,
    Blocking,
}

impl From<EffectMode> for DialogueEffectModeSnapshot {
    fn from(mode: EffectMode) -> Self {
        match mode {
            EffectMode::Deferred => Self::Deferred,
            EffectMode::Immediate => Self::Immediate,
            EffectMode::Blocking => Self::Blocking,
        }
    }
}

impl From<DialogueEffectModeSnapshot> for EffectMode {
    fn from(mode: DialogueEffectModeSnapshot) -> Self {
        match mode {
            DialogueEffectModeSnapshot::Deferred => Self::Deferred,
            DialogueEffectModeSnapshot::Immediate => Self::Immediate,
            DialogueEffectModeSnapshot::Blocking => Self::Blocking,
        }
    }
}

/// A complete effect request, kept exactly as the runtime emitted or
/// collected it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueEffectRequestSnapshot {
    pub id: String,
    pub mode: DialogueEffectModeSnapshot,
    pub function: String,
    pub args: Vec<DialogueArgumentSnapshot>,
    pub source_span: DialogueSourceSpanSnapshot,
}

/// Saved-session spelling of a [`DialogueArgument`],
/// used for effect arguments and unavailable-choice reason arguments.
///
/// Kept separate from the runtime type because its adjacently tagged serde
/// representation is the session snapshot wire format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum DialogueArgumentSnapshot {
    Identifier(String),
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

impl From<&DialogueArgument> for DialogueArgumentSnapshot {
    fn from(argument: &DialogueArgument) -> Self {
        match argument {
            DialogueArgument::Identifier(value) => Self::Identifier(value.clone()),
            DialogueArgument::String(value) => Self::String(value.clone()),
            DialogueArgument::Integer(value) => Self::Integer(*value),
            DialogueArgument::Float(value) => Self::Float(*value),
            DialogueArgument::Boolean(value) => Self::Boolean(*value),
        }
    }
}

impl From<DialogueArgumentSnapshot> for DialogueArgument {
    fn from(snapshot: DialogueArgumentSnapshot) -> Self {
        match snapshot {
            DialogueArgumentSnapshot::Identifier(value) => Self::Identifier(value),
            DialogueArgumentSnapshot::String(value) => Self::String(value),
            DialogueArgumentSnapshot::Integer(value) => Self::Integer(value),
            DialogueArgumentSnapshot::Float(value) => Self::Float(value),
            DialogueArgumentSnapshot::Boolean(value) => Self::Boolean(value),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSourceSpanSnapshot {
    pub file: String,
    pub start_line: u32,
    pub start_column: u32,
    pub end: Option<DialogueSourcePositionSnapshot>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSourcePositionSnapshot {
    pub line: u32,
    pub column: u32,
}

pub(crate) fn block_digests_snapshot(digests: BlockDigests) -> DialogueBlockDigestsSnapshot {
    DialogueBlockDigestsSnapshot {
        content: digest_snapshot(&digests.content),
        structure: digest_snapshot(&digests.structure),
    }
}

fn digest_snapshot(digest: &Digest) -> DialogueContentFingerprintSnapshot {
    DialogueContentFingerprintSnapshot {
        algorithm: DIGEST_ALGORITHM.to_owned(),
        digest: digest.as_bytes().to_vec(),
    }
}

pub(crate) fn resume_anchor_snapshot(
    anchor: &ResumeAnchor<'_>,
) -> Result<DialogueResumeAnchorSnapshot, DialogueError> {
    Ok(DialogueResumeAnchorSnapshot {
        frames: anchor
            .frames
            .iter()
            .map(|frame| {
                Ok(DialogueResumeFrameSnapshot {
                    position: position_anchor_snapshot(&frame.position)?,
                    branch: branch_snapshot(frame.branch),
                })
            })
            .collect::<Result<_, DialogueError>>()?,
        position: position_anchor_snapshot(&anchor.position)?,
    })
}

fn position_anchor_snapshot(
    anchor: &PositionAnchor<'_>,
) -> Result<DialoguePositionAnchorSnapshot, DialogueError> {
    Ok(DialoguePositionAnchorSnapshot {
        landmark: anchor.landmark.map(landmark_snapshot).transpose()?,
        trail: anchor.trail.iter().map(signature_snapshot).collect(),
    })
}

fn branch_snapshot(branch: Branch<'_>) -> DialogueBranchSnapshot {
    match branch {
        Branch::Then => DialogueBranchSnapshot::Then,
        Branch::Else => DialogueBranchSnapshot::Else,
        Branch::Arm {
            variant,
            occurrence,
        } => DialogueBranchSnapshot::Arm {
            variant: variant.map(str::to_owned),
            occurrence,
        },
    }
}

fn landmark_snapshot(landmark: Landmark<'_>) -> Result<DialogueLandmarkSnapshot, DialogueError> {
    Ok(match landmark {
        Landmark::Line { id } => DialogueLandmarkSnapshot::Line { id: id.to_owned() },
        Landmark::Prompt { line, choices } => DialogueLandmarkSnapshot::Prompt {
            line: line.map(str::to_owned),
            choices: choices
                .iter()
                .map(|choice| Ok(choice?.id.to_owned()))
                .collect::<Result<_, DialogueError>>()?,
        },
    })
}

fn signature_snapshot(signature: &Signature<'_>) -> DialogueStatementSignatureSnapshot {
    match signature {
        Signature::Divert { target } => DialogueStatementSignatureSnapshot::Divert {
            target: target.map(str::to_owned),
        },
        Signature::End => DialogueStatementSignatureSnapshot::End,
        Signature::If { condition } => DialogueStatementSignatureSnapshot::If {
            condition: condition.as_bytes().to_vec(),
        },
        Signature::Match { scrutinee } => DialogueStatementSignatureSnapshot::Match {
            scrutinee: scrutinee.as_bytes().to_vec(),
        },
        Signature::Effect {
            mode,
            function,
            arguments,
        } => DialogueStatementSignatureSnapshot::Effect {
            mode: (*mode).into(),
            function: (*function).to_owned(),
            arguments: arguments.as_bytes().to_vec(),
        },
    }
}
