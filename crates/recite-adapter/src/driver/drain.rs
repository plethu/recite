use recite_core::compiled::CompiledDialogue;
use recite_runtime::{
    DialogueContext, DialogueEffectRequest, DialogueError, DialogueEvent, EffectMode,
    LocaleResolution, SessionTraversal, ShownLine,
};

use crate::{AdapterError, AdapterErrorKind, AdapterResult};

// The runtime bounds each next_with call. A line/effect loop can nevertheless
// make an adapter operation emit forever across individually bounded calls.
const MAX_BATCH_EVENTS: usize = 10_000;

/// One batch, and the lines in it for a reload to render again.
#[derive(Default)]
pub(super) struct Drained {
    pub(super) events: Vec<DialogueEvent>,
    pub(super) lines: Vec<ShownLine>,
}

pub(super) fn drain_from_next(
    asset: &CompiledDialogue,
    session: &mut SessionTraversal<'_>,
    context: &dyn DialogueContext,
    resolution: LocaleResolution<'_>,
) -> AdapterResult<Drained> {
    match session.next_with(asset, context, resolution) {
        Ok(event) => drain_after_event(asset, session, context, resolution, event),
        Err(DialogueError::PromptPending { .. } | DialogueError::EffectPending { .. }) => {
            Ok(Drained::default())
        }
        Err(error) => Err(error.into()),
    }
}

pub(super) fn drain_after_event(
    asset: &CompiledDialogue,
    session: &mut SessionTraversal<'_>,
    context: &dyn DialogueContext,
    resolution: LocaleResolution<'_>,
    first: DialogueEvent,
) -> AdapterResult<Drained> {
    let mut events = Vec::new();
    let mut lines = Vec::new();
    let mut event = first;
    loop {
        if let DialogueEvent::Line(line) = &event {
            lines.push(ShownLine::new(asset, session.session(), line)?);
        }
        let keep_going = matches!(
            &event,
            DialogueEvent::Line(_)
                | DialogueEvent::Effect(DialogueEffectRequest {
                    mode: EffectMode::Immediate,
                    ..
                })
        );
        events.push(event);
        if !keep_going {
            return Ok(Drained { events, lines });
        }
        if events.len() == MAX_BATCH_EVENTS {
            return Err(AdapterError::with_detail(
                AdapterErrorKind::DialogueFault,
                format!("adapter operation exceeded {MAX_BATCH_EVENTS} output events"),
            ));
        }
        match session.next_with(asset, context, resolution) {
            Ok(next) => event = next,
            Err(DialogueError::PromptPending { .. } | DialogueError::EffectPending { .. }) => {
                return Ok(Drained { events, lines });
            }
            Err(error) => return Err(error.into()),
        }
    }
}
