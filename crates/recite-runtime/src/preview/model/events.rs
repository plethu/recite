use std::collections::BTreeMap;

use recite_core::{BlockId, ChoiceId, EffectId, LocaleId, compiled::CompiledAssetId};

use crate::{DialogueChoice, DialogueEffectRequest, DialogueEvent, DialogueLine, EffectAck};
use crate::{LocalizedLookupTrace, PluralLineTrace, TraversalStep, localisation::TextDomain};

use super::api::{PreviewConditionRequest, PreviewConditionResult, PreviewPromptIdentity};
use super::errors::PreviewError;
use super::revision::PreviewAssetRevision;

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewPrompt {
    pub(crate) identity: PreviewPromptIdentity,
    pub(crate) line: Option<DialogueLine>,
    pub(crate) choices: Vec<DialogueChoice>,
    pub(crate) plural_arm_count: Option<usize>,
}

impl PreviewPrompt {
    pub(crate) fn from_parts(
        identity: PreviewPromptIdentity,
        line: Option<DialogueLine>,
        choices: Vec<DialogueChoice>,
        plural_arm_count: Option<usize>,
    ) -> Self {
        Self {
            identity,
            line,
            choices,
            plural_arm_count,
        }
    }

    #[must_use]
    pub fn identity(&self) -> &PreviewPromptIdentity {
        &self.identity
    }

    #[must_use]
    pub fn line(&self) -> Option<&DialogueLine> {
        self.line.as_ref()
    }

    #[must_use]
    pub fn choices(&self) -> &[DialogueChoice] {
        &self.choices
    }

    pub(crate) fn plural_arm_count(&self) -> Option<usize> {
        self.plural_arm_count
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewEvent {
    ConditionRequested(PreviewConditionRequest),
    ConditionResult {
        request: PreviewConditionRequest,
        result: PreviewConditionResult,
    },
    Line(DialogueLine),
    Prompt(PreviewPrompt),
    /// A choice was accepted before traversal suspended on a follow-up condition.
    ///
    /// This is a presentation boundary, not a committed traversal event. A later
    /// condition failure leaves the session unchanged and emits no `ChoiceSelected`.
    ChoiceAccepted {
        prompt: PreviewPromptIdentity,
        choice_id: ChoiceId,
    },
    ChoiceSelected {
        prompt: PreviewPromptIdentity,
        choice_id: ChoiceId,
    },
    EffectRequested(DialogueEffectRequest),
    DeferredEffectScheduled(DialogueEffectRequest),
    EffectAcknowledged {
        effect_id: EffectId,
        ack: EffectAck,
    },
    End {
        deferred_effects: Vec<DialogueEffectRequest>,
    },
    Restarted {
        block: Option<BlockId>,
        locale: Option<LocaleId>,
    },
    Restored,
    RestartRequired {
        active_asset: CompiledAssetId,
        replacement_asset: CompiledAssetId,
        active_revision: PreviewAssetRevision,
        replacement_revision: PreviewAssetRevision,
    },
    Error(PreviewError),
}

impl PreviewEvent {
    pub(crate) fn from_dialogue_event(
        event: DialogueEvent,
        block: BlockId,
        plural_arm_count: Option<usize>,
    ) -> Self {
        match event {
            DialogueEvent::Line(line) => Self::Line(line),
            DialogueEvent::Prompt { line, choices } => {
                let identity = PreviewPromptIdentity {
                    block,
                    line: line.as_ref().map(|line| line.id.clone()),
                    choices: choices.iter().map(|choice| choice.id.clone()).collect(),
                };
                Self::Prompt(PreviewPrompt {
                    identity,
                    line,
                    choices,
                    plural_arm_count,
                })
            }
            DialogueEvent::Effect(effect) => Self::EffectRequested(effect),
            DialogueEvent::End { deferred_effects } => Self::End { deferred_effects },
        }
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewTrace {
    locale: Option<LocaleId>,
    variant: Option<String>,
    events: Vec<PreviewEvent>,
    plural_lines: Vec<(String, PluralLineTrace)>,
    localized_lookups: Vec<LocalizedLookupTrace>,
    latest_lookup_positions: BTreeMap<TextDomain, BTreeMap<String, usize>>,
    path: Vec<TraversalStep>,
}

impl PreviewTrace {
    pub(crate) fn new(locale: Option<LocaleId>, variant: Option<String>) -> Self {
        Self {
            locale,
            variant,
            events: Vec::new(),
            plural_lines: Vec::new(),
            localized_lookups: Vec::new(),
            latest_lookup_positions: BTreeMap::new(),
            path: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, event: PreviewEvent) {
        self.events.push(event);
    }

    #[must_use]
    pub fn locale(&self) -> Option<&LocaleId> {
        self.locale.as_ref()
    }

    #[must_use]
    pub fn variant(&self) -> Option<&str> {
        self.variant.as_deref()
    }

    #[must_use]
    pub fn events(&self) -> &[PreviewEvent] {
        &self.events
    }

    #[must_use]
    pub fn plural_line(&self, id: &str) -> Option<&PluralLineTrace> {
        self.plural_lines
            .iter()
            .rev()
            .find(|(candidate, _)| candidate == id)
            .map(|(_, trace)| trace)
    }

    /// Recorded plural deliveries in capture order, with constant-time length and indexing by skip.
    pub fn plural_lines(
        &self,
    ) -> impl ExactSizeIterator<Item = &(String, PluralLineTrace)> + DoubleEndedIterator {
        self.plural_lines.iter()
    }

    /// Recorded singular lookups in capture order, with constant-time length and indexing by skip.
    pub fn localized_lookups(
        &self,
    ) -> impl ExactSizeIterator<Item = &LocalizedLookupTrace> + DoubleEndedIterator {
        self.localized_lookups.iter()
    }

    /// Returns the latest recorded lookup for this ID and text domain.
    #[must_use]
    pub fn latest_localized_lookup(
        &self,
        id: &str,
        domain: TextDomain,
    ) -> Option<&LocalizedLookupTrace> {
        let position = self.latest_lookup_positions.get(&domain)?.get(id)?;
        self.localized_lookups.get(*position)
    }

    /// Committed block entries and branch arms in traversal order.
    #[must_use]
    pub fn path(&self) -> &[TraversalStep] {
        &self.path
    }

    pub(crate) fn merge_runtime_trace(&mut self, trace: &crate::DialogueTrace) {
        self.path.extend(trace.path());
        self.plural_lines.extend(trace.plural_lines());
        for lookup in trace.localized_lookups() {
            self.latest_lookup_positions
                .entry(lookup.domain)
                .or_default()
                .insert(lookup.id.clone(), self.localized_lookups.len());
            self.localized_lookups.push(lookup);
        }
    }
}
