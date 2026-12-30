use std::sync::Arc;

use godot::prelude::*;
use recite_runtime::{DialogueEvent, DialogueLine};

use crate::convert::{metadata_array, plural_dictionary};

use super::choice::ReciteChoice;

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteLine {
    event: Arc<DialogueEvent>,
}

impl ReciteLine {
    pub(crate) fn from_event(event: &Arc<DialogueEvent>) -> Option<Gd<Self>> {
        matches!(event.as_ref(), DialogueEvent::Line(_)).then(|| Self::new(event))
    }

    fn new(event: &Arc<DialogueEvent>) -> Gd<Self> {
        Gd::from_object(Self {
            event: Arc::clone(event),
        })
    }

    fn line(&self) -> Option<&DialogueLine> {
        match self.event.as_ref() {
            DialogueEvent::Line(line) => Some(line),
            DialogueEvent::Prompt { line, .. } => line.as_ref(),
            _ => None,
        }
    }
}

#[godot_api]
impl ReciteLine {
    #[func]
    fn id(&self) -> GString {
        self.line()
            .map_or_else(GString::new, |line| line.id.as_str().into())
    }

    #[func]
    fn source_text(&self) -> GString {
        self.line()
            .map_or_else(GString::new, |line| line.source_text.as_str().into())
    }

    #[func]
    fn text(&self) -> GString {
        self.line()
            .map_or_else(GString::new, |line| line.text.as_str().into())
    }

    #[func]
    fn has_speaker(&self) -> bool {
        self.line().is_some_and(|line| line.speaker.is_some())
    }

    #[func]
    fn speaker(&self) -> GString {
        self.line()
            .and_then(|line| line.speaker.as_ref())
            .map_or_else(GString::new, |speaker| speaker.as_str().into())
    }

    #[func]
    fn metadata(&self) -> VarArray {
        self.line()
            .map_or_else(VarArray::new, |line| metadata_array(&line.metadata))
    }

    #[func]
    fn has_plural(&self) -> bool {
        self.line().is_some_and(|line| line.plural.is_some())
    }

    #[func]
    fn plural(&self) -> VarDictionary {
        self.line()
            .and_then(|line| line.plural.as_ref())
            .map_or_else(VarDictionary::new, plural_dictionary)
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct RecitePrompt {
    event: Arc<DialogueEvent>,
}

impl RecitePrompt {
    pub(crate) fn from_event(event: &Arc<DialogueEvent>) -> Option<Gd<Self>> {
        matches!(event.as_ref(), DialogueEvent::Prompt { .. }).then(|| {
            Gd::from_object(Self {
                event: Arc::clone(event),
            })
        })
    }
}

#[godot_api]
impl RecitePrompt {
    #[func]
    fn line(&self) -> Option<Gd<ReciteLine>> {
        matches!(
            self.event.as_ref(),
            DialogueEvent::Prompt { line: Some(_), .. }
        )
        .then(|| ReciteLine::new(&self.event))
    }

    #[func]
    fn choices(&self) -> Array<Gd<ReciteChoice>> {
        ReciteChoice::for_prompt(&self.event)
    }
}
