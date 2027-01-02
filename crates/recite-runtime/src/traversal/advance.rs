use recite_core::compiled::{
    BranchArm, CompiledDivertTarget, DialogueRef, MatchArmIndex, StatementIndex, StatementRange,
    views::StatementKindView,
    views::{MatchArmView, MatchPatternView, Rows},
};

use crate::context::{DialogueContext, named_variants};
use crate::event::DialogueEvent;
use crate::session::{PendingPrompt, SessionPhase};
use crate::{DialogueError, DialogueSession};

use super::choice::prompt_choices;
use super::condition::{evaluate_condition, evaluate_enum_condition};
use super::effect::handle_effect;
use super::flow::{enter_block, enter_statement_range, finish_scene, next_statement_after};
use super::output::{LocaleLookup, LocaleResolution, dialogue_choice, dialogue_line};
use super::trace::TraversalStep;
use super::{AssetView, malformed};

const MAX_INTERNAL_STEPS: usize = 10_000;

pub fn next<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
) -> Result<DialogueEvent, DialogueError> {
    next_with_locale(asset.into(), session, context, LocaleLookup::source())
}

/// Advances traversal with explicit locale resolution options.
///
/// Use [`LocaleResolution::new`] for source-text output, or attach a locale
/// provider and optional variant to resolve text against the session locale.
pub fn next_with<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
    locale_resolution: LocaleResolution<'_>,
) -> Result<DialogueEvent, DialogueError> {
    let locale = session.locale().cloned();

    next_with_locale(
        asset.into(),
        session,
        context,
        LocaleLookup::from_resolution(locale.as_ref(), locale_resolution),
    )
}

fn next_with_locale(
    asset: DialogueRef<'_>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
    locale: LocaleLookup<'_>,
) -> Result<DialogueEvent, DialogueError> {
    next_in_asset(
        AssetView::matching(asset, session)?,
        session,
        context,
        locale,
    )
}

pub(super) fn next_in_asset(
    asset_view: AssetView<'_>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
    locale: LocaleLookup<'_>,
) -> Result<DialogueEvent, DialogueError> {
    match &mut session.phase {
        SessionPhase::Running => {}
        SessionPhase::Ended => return Err(DialogueError::SessionEnded),
        SessionPhase::AwaitingEffect(effect) => {
            if effect.reemit_on_next {
                effect.reemit_on_next = false;
                return Ok(DialogueEvent::Effect(effect.request.clone()));
            }
            return Err(DialogueError::EffectPending {
                effect: effect.request.id.clone(),
            });
        }
        SessionPhase::AwaitingChoice(prompt) => {
            if prompt.reemit_on_next {
                // Render before clearing the flag, so a host that fixes a
                // missing value or locale can retry the presentation.
                let prompt = prompt.clone();
                let event = represent_prompt(asset_view, session, &prompt, locale)?;
                if let SessionPhase::AwaitingChoice(pending) = &mut session.phase {
                    pending.reemit_on_next = false;
                }
                return Ok(event);
            }
            return Err(DialogueError::PromptPending {
                choices: prompt.choice_ids(),
            });
        }
    }

    for _ in 0..MAX_INTERNAL_STEPS {
        let default_speaker = asset_view
            .dialogue()
            .block_default_speaker(session.current_block)?;
        let current_statements = asset_view.statement_range(session.current_range)?;
        let next_statement = session.next_statement.as_u32() as usize;

        if next_statement == current_statements.end {
            if let Some(frame) = session.continuation_stack.pop() {
                session.current_range = frame.range;
                session.next_statement = frame.next_statement;
                continue;
            }

            return finish_scene(session);
        }
        if !current_statements.contains(&next_statement) {
            let block = asset_view.block_at(session.current_block)?;
            return Err(malformed(format!(
                "session statement pointer {} is outside active range {}..{} in block `{}`",
                session.next_statement.as_u32(),
                current_statements.start,
                current_statements.end,
                block.id,
            )));
        }

        let statement = asset_view.statement_at(session.next_statement)?;
        match &statement.kind {
            StatementKindView::Line(line) => {
                let event =
                    DialogueEvent::Line(dialogue_line(asset_view, *line, default_speaker, locale)?);
                session.next_statement = next_statement_after(session.next_statement)?;
                return session.emit(event);
            }
            StatementKindView::Prompt { line, choices } => {
                let choice_range = *choices;
                if choice_range.is_empty() {
                    return Err(malformed(format!(
                        "prompt statement at index {} has no choices",
                        session.next_statement.as_u32()
                    )));
                }

                let line = line
                    .map(|line| dialogue_line(asset_view, line, default_speaker, locale))
                    .transpose()?;
                let prompt_choices = prompt_choices(asset_view, choice_range, context, locale)?;
                let prompt_statement = session.next_statement;
                session.next_statement = next_statement_after(session.next_statement)?;
                let choice_ids = prompt_choices.events.iter().map(|choice| choice.id.clone());
                session.previous_prompt_choices.clear();
                if session.previous_prompt_choices.capacity() > choice_ids.len().saturating_mul(2) {
                    session.previous_prompt_choices.shrink_to_fit();
                }
                session.previous_prompt_choices.extend(choice_ids);
                session.phase = SessionPhase::AwaitingChoice(PendingPrompt {
                    statement: prompt_statement,
                    choices: prompt_choices.pending,
                    reemit_on_next: false,
                });

                return session.emit(DialogueEvent::Prompt {
                    line,
                    choices: prompt_choices.events,
                });
            }
            StatementKindView::Divert(target) => match target {
                CompiledDivertTarget::Block(block_index) => {
                    let statements = asset_view.dialogue().block_statements(*block_index)?;
                    enter_block(session, *block_index, statements, locale.trace);
                }
                CompiledDivertTarget::End => return finish_scene(session),
            },
            StatementKindView::End => {
                return finish_scene(session);
            }
            StatementKindView::If {
                condition,
                then_statements,
                else_statements,
            } => {
                let condition_is_true = evaluate_condition(context, *condition)?;
                let (arm, selected_range) = if condition_is_true {
                    (BranchArm::Then, *then_statements)
                } else {
                    (BranchArm::Else, *else_statements)
                };
                record_branch(locale, session.next_statement, arm);
                let continuation = next_statement_after(session.next_statement)?;
                enter_statement_range(asset_view, session, selected_range, continuation)?;
            }
            StatementKindView::Match { scrutinee, arms } => {
                let arm_rows = asset_view.match_arms(*arms)?;
                let variant = evaluate_enum_condition(context, *scrutinee, arm_rows)?;
                let (arm, selected_range) =
                    select_match_arm(arms.start, arm_rows, scrutinee.function, variant)?;
                record_branch(locale, session.next_statement, BranchArm::Match(arm));
                let continuation = next_statement_after(session.next_statement)?;
                enter_statement_range(asset_view, session, selected_range, continuation)?;
            }
            StatementKindView::Effect(effect_index) => {
                if let Some(event) = handle_effect(asset_view, session, *effect_index)? {
                    return session.emit(event);
                }
            }
        }
    }

    Err(DialogueError::TraversalLimitExceeded {
        limit: MAX_INTERNAL_STEPS,
    })
}

/// Presents a restored prompt again with its saved availability. Like a
/// restored blocking effect, the repeat does not advance the trace counter,
/// and conditions are not queried again.
fn represent_prompt(
    asset: AssetView<'_>,
    session: &DialogueSession,
    prompt: &PendingPrompt,
    locale: LocaleLookup<'_>,
) -> Result<DialogueEvent, DialogueError> {
    let block = asset.block_at(session.current_block)?;
    let StatementKindView::Prompt { line, choices } = &asset.statement_at(prompt.statement)?.kind
    else {
        return Err(malformed(format!(
            "pending prompt statement {} is not a prompt",
            prompt.statement.as_u32()
        )));
    };
    let line = line
        .map(|line| dialogue_line(asset, line, block.default_speaker, locale))
        .transpose()?;
    let compiled = asset.choices(*choices)?;
    // ast-grep-ignore: hot-path-allocation -- a resumed prompt's choice events are the host's to keep.
    let mut events = Vec::with_capacity(prompt.choices.len());
    for (index, pending) in prompt.choices.iter().enumerate() {
        let missing = || {
            malformed(format!(
                "pending prompt choice `{}` is not in its compiled prompt",
                pending.id
            ))
        };
        if index >= compiled.len() {
            return Err(missing());
        }
        let choice = compiled.get(index)?;
        if choice.id != pending.id.as_str() {
            return Err(missing());
        }
        events.push(dialogue_choice(
            asset,
            &choice,
            pending.availability.clone(),
            locale,
        )?);
    }
    Ok(DialogueEvent::Prompt {
        line,
        choices: events,
    })
}

fn record_branch(locale: LocaleLookup<'_>, statement: StatementIndex, arm: BranchArm) {
    if let Some(trace) = locale.trace {
        trace.record_step(TraversalStep::TookBranch { statement, arm });
    }
}

fn select_match_arm<'a>(
    first: MatchArmIndex,
    arms: Rows<'a, MatchArmView<'a>>,
    function: &str,
    variant: String,
) -> Result<(MatchArmIndex, StatementRange), DialogueError> {
    let mut wildcard_range = None;

    for (index, arm) in (first.as_u32()..).map(MatchArmIndex::new).zip(arms.iter()) {
        let arm = arm?;
        match &arm.pattern {
            MatchPatternView::Variant(value) if *value == variant => {
                return Ok((index, arm.statements));
            }
            MatchPatternView::Wildcard if wildcard_range.is_none() => {
                wildcard_range = Some((index, arm.statements));
            }
            MatchPatternView::Variant(_) | MatchPatternView::Wildcard => {}
        }
    }

    // With a schema the compiler rejects a non-exhaustive match, so an
    // unhandled variant is a host value outside the enum, not a bad asset.
    wildcard_range.ok_or_else(|| DialogueError::UnhandledConditionEnumVariant {
        function: function.to_owned(),
        variant,
        handled: named_variants(arms).map(str::to_owned).collect(),
    })
}
