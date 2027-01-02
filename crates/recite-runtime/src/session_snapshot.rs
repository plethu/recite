use recite_core::{
    ChoiceId, LocaleId,
    compiled::{
        ContentFingerprint, DialogueRef, StatementIndex, StatementRange,
        views::{SchemaFingerprintView, SourceFileView},
    },
};
use serde::{Deserialize, Serialize};

use crate::DialogueSession;
use crate::session::{PendingEffect, PendingPrompt, SessionPhase, StatementFrame};

pub const CURRENT_SESSION_SNAPSHOT_FORMAT_VERSION: u16 = 1;

mod anchor;
mod availability_wire;
mod borrowed;
mod conversion;
mod effect;
mod error;

pub(crate) use crate::anchor::DigestCache as SnapshotCache;
pub use anchor::{
    DialogueArgumentSnapshot, DialogueBlockDigestsSnapshot, DialogueBranchSnapshot,
    DialogueEffectModeSnapshot, DialogueEffectRequestSnapshot, DialogueLandmarkSnapshot,
    DialoguePositionAnchorSnapshot, DialogueResumeAnchorSnapshot, DialogueResumeFrameSnapshot,
    DialogueSourcePositionSnapshot, DialogueSourceSpanSnapshot, DialogueStatementSignatureSnapshot,
};
pub(crate) use anchor::{block_digests_snapshot, resume_anchor_snapshot};
pub(crate) use borrowed::SessionSnapshotRef;
pub use conversion::DialogueSessionSnapshotConversionError;
pub(crate) use conversion::{availability_from_snapshot, availability_snapshot};
pub(crate) use effect::EffectRequestRef;
pub use effect::{effect_request_from_snapshot, effect_request_snapshot};
pub use error::DialogueSessionSnapshotError;

/// Versioned structural save data for a dialogue session.
///
/// Snapshots contain only compact runtime state and compiled asset identity references.
/// They are not a tamper-proof proof that the state was produced by a previous
/// honest traversal. Hosts that treat save data as untrusted should
/// authenticate or encrypt encoded snapshots before restoring them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionSnapshot {
    pub snapshot_format_version: u16,
    pub asset_id: String,
    pub asset_format_version: u16,
    pub asset_compiler_compatibility_version: u16,
    pub compiler_version: String,
    pub source_map_id: String,
    pub compiled_payload_fingerprint: DialogueContentFingerprintSnapshot,
    pub schema_fingerprint: DialogueSchemaFingerprintSnapshot,
    pub sources: Vec<DialogueSessionSourceSnapshot>,
    /// Authored ID of the block the session was saved in.
    pub block_id: String,
    pub block_digests: DialogueBlockDigestsSnapshot,
    // ast-grep-ignore: rust-numeric-identities — compatibility: a published save field
    pub current_block: u32,
    pub current_range: DialogueSessionRangeSnapshot,
    // ast-grep-ignore: rust-numeric-identities — compatibility: a published save field
    pub next_statement: u32,
    pub continuation_stack: Vec<DialogueSessionFrameSnapshot>,
    /// The saved position expressed through stable IDs, used to resume the
    /// session in a patched asset.
    pub resume_anchor: DialogueResumeAnchorSnapshot,
    pub pending_prompt: Option<DialogueSessionPendingPromptSnapshot>,
    pub pending_effect: Option<DialogueSessionPendingEffectSnapshot>,
    pub previous_prompt_choices: Vec<String>,
    pub selected_choice_history: Vec<String>,
    pub deferred_effects: Vec<DialogueEffectRequestSnapshot>,
    /// Wire form of the session locale; restoring parses it into a
    /// [`recite_core::LocaleId`].
    pub locale: Option<String>,
    pub trace_counter: u64,
    pub ended: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionRangeSnapshot {
    pub start: u32,
    pub len: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionFrameSnapshot {
    pub range: DialogueSessionRangeSnapshot,
    // ast-grep-ignore: rust-numeric-identities — compatibility: a published save field
    pub next_statement: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionPendingPromptSnapshot {
    // ast-grep-ignore: rust-numeric-identities — compatibility: a published save field
    pub statement: u32,
    pub choices: Vec<DialogueSessionPendingChoiceSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionPendingChoiceSnapshot {
    pub id: String,
    pub availability: DialogueChoiceAvailabilitySnapshot,
}

/// Saved choice availability. It is encoded as the flat
/// `{ is_available, primary_reason, reason_tree }` record, and decoding
/// rejects an available choice that carries reasons.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    try_from = "availability_wire::AvailabilityRecord",
    into = "availability_wire::AvailabilityRecord"
)]
pub enum DialogueChoiceAvailabilitySnapshot {
    Available,
    Unavailable(Box<DialogueChoiceUnavailabilitySnapshot>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogueChoiceUnavailabilitySnapshot {
    pub primary_reason: Option<DialogueChoiceAvailabilityReasonSnapshot>,
    pub reason_tree: Option<DialogueChoiceAvailabilityReasonTreeSnapshot>,
}

impl DialogueChoiceAvailabilitySnapshot {
    #[must_use]
    pub fn unavailable(
        primary_reason: Option<DialogueChoiceAvailabilityReasonSnapshot>,
        reason_tree: Option<DialogueChoiceAvailabilityReasonTreeSnapshot>,
    ) -> Self {
        Self::Unavailable(Box::new(DialogueChoiceUnavailabilitySnapshot {
            primary_reason,
            reason_tree,
        }))
    }

    #[must_use]
    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    #[must_use]
    pub fn primary_reason(&self) -> Option<&DialogueChoiceAvailabilityReasonSnapshot> {
        match self {
            Self::Available => None,
            Self::Unavailable(reasons) => reasons.primary_reason.as_ref(),
        }
    }

    #[must_use]
    pub fn reason_tree(&self) -> Option<&DialogueChoiceAvailabilityReasonTreeSnapshot> {
        match self {
            Self::Available => None,
            Self::Unavailable(reasons) => reasons.reason_tree.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueChoiceAvailabilityReasonSnapshot {
    pub id: String,
    pub source_text: String,
    pub text: String,
    pub origin: Option<DialogueChoiceAvailabilityReasonOriginSnapshot>,
    pub args: Vec<DialogueChoiceAvailabilityReasonArgSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueChoiceAvailabilityReasonOriginSnapshot {
    ConditionCall {
        function: String,
        args: Vec<DialogueArgumentSnapshot>,
    },
    RequirementExpression {
        source_text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueChoiceAvailabilityReasonArgSnapshot {
    pub name: String,
    pub value: DialogueArgumentSnapshot,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueChoiceAvailabilityReasonTreeSnapshot {
    All(Vec<DialogueChoiceAvailabilityReasonTreeSnapshot>),
    Any(Vec<DialogueChoiceAvailabilityReasonTreeSnapshot>),
    Reason(DialogueChoiceAvailabilityReasonSnapshot),
    RequirementSourceText(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionPendingEffectSnapshot {
    // ast-grep-ignore: rust-numeric-identities — compatibility: a published save field
    pub statement: u32,
    pub request: DialogueEffectRequestSnapshot,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueSessionSourceSnapshot {
    pub path: String,
    pub fingerprint: DialogueContentFingerprintSnapshot,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueContentFingerprintSnapshot {
    pub algorithm: String,
    pub digest: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueSchemaFingerprintSnapshot {
    Fingerprint(DialogueContentFingerprintSnapshot),
    NoSchema,
}

/// Captures the current session as trusted structural save data.
///
/// The asset must be the one the session runs against; it supplies the
/// stable block, line and choice IDs that let the save resume in a patched
/// asset. The returned snapshot is intended to be stored by the host save
/// system. It should be authenticated by that host if users or external
/// systems can modify saves before restore.
pub fn snapshot_session<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &DialogueSession,
) -> Result<DialogueSessionSnapshot, DialogueSessionSnapshotError> {
    let asset = asset.into();
    snapshot_with(asset, session, None, &mut SnapshotCache::default())
}

/// [`snapshot_session`] with the session's sources already in snapshot form and its block's
/// digests taken from `cache`.
pub(crate) fn snapshot_with(
    asset: DialogueRef<'_>,
    session: &DialogueSession,
    sources: Option<Vec<DialogueSessionSourceSnapshot>>,
    cache: &mut SnapshotCache,
) -> Result<DialogueSessionSnapshot, DialogueSessionSnapshotError> {
    let borrowed = SessionSnapshotRef::with_cache(asset, session, cache)?;
    Ok(DialogueSessionSnapshot {
        snapshot_format_version: CURRENT_SESSION_SNAPSHOT_FORMAT_VERSION,
        asset_id: session.asset_id.as_str().to_owned(),
        asset_format_version: session.format_version,
        asset_compiler_compatibility_version: session.compiler_compatibility_version,
        compiler_version: session.compiler_version.as_str().to_owned(),
        source_map_id: session.source_map_id.as_str().to_owned(),
        compiled_payload_fingerprint: content_fingerprint_snapshot(
            &session.compiled_payload_fingerprint,
        ),
        schema_fingerprint: schema_fingerprint_snapshot((&session.schema_fingerprint).into()),
        sources: match sources {
            Some(sources) => sources,
            None => asset
                .sources()
                .iter()
                .map(|source| Ok(source_snapshot(&source?)))
                .collect::<Result<_, crate::DialogueError>>()?,
        },
        block_id: borrowed.block_id().to_owned(),
        block_digests: borrowed.block_digests(),
        current_block: session.current_block.as_u32(),
        current_range: range_snapshot(session.current_range),
        next_statement: session.next_statement.as_u32(),
        continuation_stack: session
            .continuation_stack
            .iter()
            .map(frame_snapshot)
            .collect(),
        resume_anchor: resume_anchor_snapshot(borrowed.resume_anchor())?,
        pending_prompt: match &session.phase {
            SessionPhase::AwaitingChoice(prompt) => Some(pending_prompt_snapshot(prompt)),
            _ => None,
        },
        pending_effect: match &session.phase {
            SessionPhase::AwaitingEffect(effect) => Some(pending_effect_snapshot(effect)),
            _ => None,
        },
        previous_prompt_choices: choice_ids_snapshot(&session.previous_prompt_choices),
        selected_choice_history: choice_ids_snapshot(&session.selected_choice_history),
        deferred_effects: session
            .deferred_effects
            .iter()
            .map(effect_request_snapshot)
            .collect(),
        locale: session
            .locale
            .as_ref()
            .map(LocaleId::as_str)
            .map(str::to_owned),
        trace_counter: session.trace_counter,
        ended: matches!(session.phase, SessionPhase::Ended),
    })
}

pub(crate) fn statement_range(snapshot: DialogueSessionRangeSnapshot) -> StatementRange {
    StatementRange::new(StatementIndex::new(snapshot.start), snapshot.len)
}

pub(crate) fn source_snapshot(source: &SourceFileView<'_>) -> DialogueSessionSourceSnapshot {
    DialogueSessionSourceSnapshot {
        path: source.path.to_owned(),
        fingerprint: fingerprint_snapshot(source.algorithm, source.digest),
    }
}

pub(crate) fn schema_fingerprint_snapshot(
    fingerprint: SchemaFingerprintView<'_>,
) -> DialogueSchemaFingerprintSnapshot {
    match fingerprint {
        SchemaFingerprintView::Fingerprint { algorithm, digest } => {
            DialogueSchemaFingerprintSnapshot::Fingerprint(fingerprint_snapshot(algorithm, digest))
        }
        SchemaFingerprintView::NoSchema => DialogueSchemaFingerprintSnapshot::NoSchema,
    }
}

fn frame_snapshot(frame: &StatementFrame) -> DialogueSessionFrameSnapshot {
    DialogueSessionFrameSnapshot {
        range: range_snapshot(frame.range),
        next_statement: frame.next_statement.as_u32(),
    }
}

fn pending_prompt_snapshot(prompt: &PendingPrompt) -> DialogueSessionPendingPromptSnapshot {
    DialogueSessionPendingPromptSnapshot {
        statement: prompt.statement.as_u32(),
        choices: prompt
            .choices
            .iter()
            .map(|choice| DialogueSessionPendingChoiceSnapshot {
                id: choice.id.as_str().to_owned(),
                availability: availability_snapshot(&choice.availability),
            })
            .collect(),
    }
}

fn pending_effect_snapshot(effect: &PendingEffect) -> DialogueSessionPendingEffectSnapshot {
    DialogueSessionPendingEffectSnapshot {
        statement: effect.statement.as_u32(),
        request: effect_request_snapshot(&effect.request),
    }
}

fn choice_ids_snapshot(choice_ids: &[ChoiceId]) -> Vec<String> {
    choice_ids
        .iter()
        .map(|choice_id| choice_id.as_str().to_owned())
        .collect()
}

fn range_snapshot(range: StatementRange) -> DialogueSessionRangeSnapshot {
    DialogueSessionRangeSnapshot {
        start: range.start.as_u32(),
        len: range.len,
    }
}

pub(crate) fn content_fingerprint_snapshot(
    fingerprint: &ContentFingerprint,
) -> DialogueContentFingerprintSnapshot {
    fingerprint_snapshot(
        fingerprint.algorithm().as_str(),
        fingerprint.digest().as_bytes(),
    )
}

fn fingerprint_snapshot(algorithm: &str, digest: &[u8]) -> DialogueContentFingerprintSnapshot {
    DialogueContentFingerprintSnapshot {
        algorithm: algorithm.to_owned(),
        digest: digest.to_vec(),
    }
}

#[cfg(test)]
mod tests;
