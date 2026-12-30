use std::sync::Arc;

use godot::prelude::*;
use recite_runtime::{DialogueEffectRequest, DialogueEvent, resume::ResumeFallback};

use crate::convert::{effect_args_array, source_span_dictionary};

struct EffectIndex(usize);

enum EffectSource {
    Event(Arc<DialogueEvent>),
    Ending(Arc<DialogueEvent>, EffectIndex),
    FallbackDeferred(Arc<ResumeFallback>, EffectIndex),
    FallbackPending(Arc<ResumeFallback>),
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteEffect {
    source: EffectSource,
}

impl ReciteEffect {
    pub(crate) fn from_event(event: &Arc<DialogueEvent>) -> Option<Gd<Self>> {
        matches!(event.as_ref(), DialogueEvent::Effect(_))
            .then(|| Self::new(EffectSource::Event(Arc::clone(event))))
    }

    pub(super) fn fallback_pending(fallback: &Arc<ResumeFallback>) -> Option<Gd<Self>> {
        fallback
            .pending_effect
            .as_ref()
            .map(|_| Self::new(EffectSource::FallbackPending(Arc::clone(fallback))))
    }

    pub(super) fn fallback_deferred(fallback: &Arc<ResumeFallback>) -> Array<Gd<Self>> {
        fallback
            .deferred_effects
            .iter()
            .enumerate()
            .map(|(index, _)| {
                Self::new(EffectSource::FallbackDeferred(
                    Arc::clone(fallback),
                    EffectIndex(index),
                ))
            })
            .collect()
    }

    fn new(source: EffectSource) -> Gd<Self> {
        Gd::from_object(Self { source })
    }

    fn effect(&self) -> Option<&DialogueEffectRequest> {
        match &self.source {
            EffectSource::Event(event) => match event.as_ref() {
                DialogueEvent::Effect(effect) => Some(effect),
                _ => None,
            },
            EffectSource::Ending(event, index) => match event.as_ref() {
                DialogueEvent::End { deferred_effects } => deferred_effects.get(index.0),
                _ => None,
            },
            EffectSource::FallbackDeferred(fallback, index) => {
                fallback.deferred_effects.get(index.0)
            }
            EffectSource::FallbackPending(fallback) => fallback.pending_effect.as_ref(),
        }
    }
}

#[godot_api]
impl ReciteEffect {
    #[func]
    fn id(&self) -> GString {
        self.effect()
            .map_or_else(GString::new, |effect| effect.id.as_str().into())
    }

    #[func]
    fn mode(&self) -> GString {
        self.effect()
            .map_or_else(GString::new, |effect| effect.mode.as_str().into())
    }

    #[func]
    fn function(&self) -> GString {
        self.effect()
            .map_or_else(GString::new, |effect| effect.function.as_str().into())
    }

    #[func]
    fn args(&self) -> VarArray {
        self.effect().map_or_else(VarArray::new, effect_args_array)
    }

    #[func]
    fn source_span(&self) -> VarDictionary {
        self.effect().map_or_else(VarDictionary::new, |effect| {
            source_span_dictionary(&effect.source_span)
        })
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteEnding {
    event: Arc<DialogueEvent>,
}

impl ReciteEnding {
    pub(crate) fn from_event(event: &Arc<DialogueEvent>) -> Option<Gd<Self>> {
        matches!(event.as_ref(), DialogueEvent::End { .. }).then(|| {
            Gd::from_object(Self {
                event: Arc::clone(event),
            })
        })
    }
}

#[godot_api]
impl ReciteEnding {
    #[func]
    fn deferred_effects(&self) -> Array<Gd<ReciteEffect>> {
        let DialogueEvent::End { deferred_effects } = self.event.as_ref() else {
            return Array::new();
        };
        deferred_effects
            .iter()
            .enumerate()
            .map(|(index, _)| {
                ReciteEffect::new(EffectSource::Ending(
                    Arc::clone(&self.event),
                    EffectIndex(index),
                ))
            })
            .collect()
    }
}
