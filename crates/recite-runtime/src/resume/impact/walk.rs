//! Walk a baseline asset's reachable save points and classify each one.

use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use recite_core::{
    BlockId, ChoiceId, LineId, SourceSpan,
    ast::EffectMode,
    compiled::{
        BlockIndex, CompiledDialogue, ContentFingerprint, StatementIndex, StatementRange,
        views::{MatchPatternView, StatementKindView},
    },
};

use crate::session::{
    PendingEffect, PendingPrompt, PendingPromptChoice, SessionPhase, StatementFrame,
};
use crate::session_snapshot::{
    DialogueSessionSnapshotError, DialogueSessionSourceSnapshot, SnapshotCache, snapshot_with,
    source_snapshot,
};
use crate::traversal::{
    AssetView, dialogue_effect_request, runtime_effect_request_for_trace_counter,
};
use crate::{ChoiceAvailability, DialogueError, DialogueSession, DialogueSessionOptions};

use super::super::landmarks::ResumeCache;
use super::super::outcome::{ResumeOptions, SessionResume};
use super::super::relocate::resume_in;
use super::claims::BlockWalk;
use super::{SavePointImpact, SavePointKind, SavePointOutcome};

pub(super) struct Walker<'a> {
    baseline: &'a CompiledDialogue,
    view: AssetView<'a>,
    candidate_view: AssetView<'a>,
    payload: ContentFingerprint,
    /// The baseline's sources in snapshot form, lent to each point's snapshot in turn, so a save
    /// point costs the same however many source files the asset has.
    sources: Vec<DialogueSessionSourceSnapshot>,
    baseline_cache: SnapshotCache,
    candidate_cache: ResumeCache,
    frames: Vec<StatementFrame>,
    points: Vec<SavePointImpact>,
}

/// A save point before it is classified.
struct Point {
    kind: SavePointKind,
    span: SourceSpan,
    range: StatementRange,
    next: StatementIndex,
    phase: SessionPhase,
    prompt_choices: Vec<ChoiceId>,
}

impl<'a> Walker<'a> {
    pub(super) fn new(
        baseline: &'a CompiledDialogue,
        view: AssetView<'a>,
        candidate_view: AssetView<'a>,
        payload: ContentFingerprint,
    ) -> Self {
        Self {
            baseline,
            view,
            candidate_view,
            payload,
            sources: baseline
                .sources
                .iter()
                .map(|source| source_snapshot(&source.into()))
                .collect(),
            baseline_cache: SnapshotCache::default(),
            candidate_cache: ResumeCache::for_many_resumes(),
            frames: Vec::new(),
            points: Vec::new(),
        }
    }
}

impl BlockWalk for Walker<'_> {
    type Point = SavePointImpact;
    type Error = DialogueSessionSnapshotError;

    fn block(&mut self, index: BlockIndex) -> Result<(), DialogueSessionSnapshotError> {
        let block = self.view.block_at(index)?;
        self.frames.clear();
        self.classify(
            index,
            Point {
                kind: SavePointKind::BlockStart,
                span: self.view.source_span(block.source_map)?,
                range: block.statements,
                next: block.statements.start,
                phase: SessionPhase::Running,
                prompt_choices: Vec::new(),
            },
        )?;
        self.range(index, block.statements).map(|_| ())
    }

    /// The points classified since the last call, in walk order.
    fn take_points(&mut self) -> Vec<SavePointImpact> {
        mem::take(&mut self.points)
    }
}

impl Walker<'_> {
    /// Walks a range, returning whether traversal always leaves it before its
    /// end, so statements after the branch that holds it are unreachable.
    fn range(
        &mut self,
        block: BlockIndex,
        range: StatementRange,
    ) -> Result<bool, DialogueSessionSnapshotError> {
        for position in self.view.statement_range(range)? {
            let index = StatementIndex::new(u32::try_from(position).unwrap_or(u32::MAX));
            let next = StatementIndex::new(index.as_u32() + 1);
            let statement = self.view.statement_at(index)?;
            let span = self.view.source_span(statement.source_map)?;
            let point = |kind, phase, prompt_choices| Point {
                kind,
                span: span.clone(),
                range,
                next,
                phase,
                prompt_choices,
            };
            match &statement.kind {
                StatementKindView::Line(line) => {
                    let line =
                        LineId::new(self.view.line_at(*line)?.id).map_err(DialogueError::from)?;
                    self.classify(
                        block,
                        point(
                            SavePointKind::AfterLine { line },
                            SessionPhase::Running,
                            Vec::new(),
                        ),
                    )?;
                }
                StatementKindView::Prompt { line, choices } => {
                    let line = line
                        .map(|line| {
                            LineId::new(self.view.line_at(line)?.id).map_err(DialogueError::from)
                        })
                        .transpose()?;
                    let choices = self.view.choices(*choices)?;
                    let mut ids = Vec::with_capacity(choices.len());
                    let mut pending_choices = Vec::with_capacity(choices.len());
                    for choice in choices.iter() {
                        let choice = choice.map_err(DialogueError::from)?;
                        let id = ChoiceId::new(choice.id).map_err(DialogueError::from)?;
                        ids.push(id.clone());
                        pending_choices.push(PendingPromptChoice {
                            id,
                            target: choice.target,
                            availability: ChoiceAvailability::Available,
                        });
                    }
                    let pending = PendingPrompt {
                        statement: index,
                        choices: pending_choices,
                        reemit_on_next: false,
                    };
                    self.classify(
                        block,
                        point(
                            SavePointKind::Prompt {
                                line,
                                choices: ids.clone(),
                            },
                            SessionPhase::AwaitingChoice(pending),
                            ids,
                        ),
                    )?;
                    // Every choice leaves for its target, so later statements
                    // in this range are unreachable.
                    return Ok(true);
                }
                StatementKindView::Effect(effect) => {
                    let effect = self.view.effect_at(*effect)?;
                    let function = effect.function.to_owned();
                    match effect.mode {
                        EffectMode::Blocking => {
                            let request = runtime_effect_request_for_trace_counter(
                                dialogue_effect_request(self.view, effect)?,
                                1,
                            )?;
                            self.classify(
                                block,
                                point(
                                    SavePointKind::BlockingEffect { function },
                                    SessionPhase::AwaitingEffect(PendingEffect {
                                        statement: index,
                                        request,
                                        reemit_on_next: false,
                                    }),
                                    Vec::new(),
                                ),
                            )?;
                        }
                        EffectMode::Immediate => self.classify(
                            block,
                            point(
                                SavePointKind::AfterImmediateEffect { function },
                                SessionPhase::Running,
                                Vec::new(),
                            ),
                        )?,
                        EffectMode::Deferred => {}
                    }
                }
                StatementKindView::If {
                    then_statements,
                    else_statements,
                    ..
                } => {
                    let (then_statements, else_statements) = (*then_statements, *else_statements);
                    let then_leaves = self.nested(block, range, next, then_statements)?;
                    let else_leaves = self.nested(block, range, next, else_statements)?;
                    if then_leaves && else_leaves {
                        return Ok(true);
                    }
                }
                StatementKindView::Match { arms, .. } => {
                    // A match always selects an arm, so it leaves when every
                    // arm it can select does. Like traversal, it selects the
                    // first arm for a variant and the first wildcard, so a
                    // repeated arm never runs.
                    let mut every_arm_leaves = true;
                    let mut variants = BTreeSet::new();
                    let mut wildcard = false;
                    for arm in self.view.match_arms(*arms)?.iter() {
                        let arm = arm.map_err(DialogueError::from)?;
                        let first = match arm.pattern {
                            MatchPatternView::Variant(variant) => variants.insert(variant),
                            MatchPatternView::Wildcard => !std::mem::replace(&mut wildcard, true),
                        };
                        if first {
                            every_arm_leaves &= self.nested(block, range, next, arm.statements)?;
                        }
                    }
                    if every_arm_leaves {
                        return Ok(true);
                    }
                }
                // Nothing after a divert or an end in this range can run.
                StatementKindView::Divert(_) | StatementKindView::End => return Ok(true),
            }
        }
        Ok(false)
    }

    fn nested(
        &mut self,
        block: BlockIndex,
        parent: StatementRange,
        continuation: StatementIndex,
        child: StatementRange,
    ) -> Result<bool, DialogueSessionSnapshotError> {
        self.frames.push(StatementFrame {
            range: parent,
            next_statement: continuation,
        });
        let result = self.range(block, child);
        self.frames.pop();
        result
    }

    fn classify(
        &mut self,
        block_index: BlockIndex,
        point: Point,
    ) -> Result<(), DialogueSessionSnapshotError> {
        let block = self.view.block_at(block_index)?;
        let mut session = DialogueSession::new(
            self.baseline.header.clone(),
            self.view.dialogue().source_digest(),
            block_index,
            block.statements,
            self.payload.clone(),
            DialogueSessionOptions::new(),
        );
        session.current_range = point.range;
        session.next_statement = point.next;
        session.continuation_stack.clone_from(&self.frames);
        session.trace_counter = 1;
        session.previous_prompt_choices = point.prompt_choices;
        session.phase = point.phase;
        session.deferred_effects = Arc::new(Vec::new());
        let sources = mem::take(&mut self.sources);
        let snapshot = snapshot_with(
            self.baseline.into(),
            &session,
            Some(sources),
            &mut self.baseline_cache,
        )?;
        let resumed = resume_in(
            self.candidate_view,
            &snapshot,
            &ResumeOptions::new(),
            &mut self.candidate_cache,
        );
        self.sources = snapshot.sources;
        let outcome = match resumed? {
            SessionResume::Resumed { report, .. } => SavePointOutcome::Resumes {
                level: report.level,
                prompt: report.prompt,
            },
            SessionResume::Fallback(fallback) => SavePointOutcome::Fallback {
                reason: fallback.reason,
                block_available: fallback.block_available,
            },
        };
        let candidate_block_span = match self.candidate_view.lookup_block(block.id) {
            Ok(index) => {
                let candidate_block = self.candidate_view.block_at(index)?;
                Some(
                    self.candidate_view
                        .source_span(candidate_block.source_map)?,
                )
            }
            Err(DialogueError::UnknownBlock { .. }) => None,
            Err(error) => return Err(error.into()),
        };
        self.points.push(SavePointImpact {
            block_id: BlockId::new(block.id).map_err(DialogueError::from)?,
            kind: point.kind,
            baseline_span: point.span,
            candidate_block_span,
            outcome,
        });
        Ok(())
    }
}
