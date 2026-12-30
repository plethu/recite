use std::sync::Arc;

use godot::prelude::*;
use recite_runtime::{ChoiceAvailability, DialogueChoice, DialogueEvent};

use crate::convert::{choice_echo, metadata_array};

use super::reason::{ReciteChoiceAvailabilityReason, ReciteChoiceAvailabilityReasonTree};

#[derive(Clone, Copy)]
struct ChoiceIndex(usize);

#[derive(Clone)]
pub(super) struct ChoiceSource {
    event: Arc<DialogueEvent>,
    index: ChoiceIndex,
}

impl ChoiceSource {
    fn choice(&self) -> Option<&DialogueChoice> {
        match self.event.as_ref() {
            DialogueEvent::Prompt { choices, .. } => choices.get(self.index.0),
            _ => None,
        }
    }

    pub(super) fn availability(&self) -> Option<&ChoiceAvailability> {
        self.choice().map(|choice| &choice.availability)
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteChoice {
    source: ChoiceSource,
}

impl ReciteChoice {
    pub(super) fn for_prompt(event: &Arc<DialogueEvent>) -> Array<Gd<Self>> {
        let DialogueEvent::Prompt { choices, .. } = event.as_ref() else {
            return Array::new();
        };
        choices
            .iter()
            .enumerate()
            .map(|(index, _)| {
                Gd::from_object(Self {
                    source: ChoiceSource {
                        event: Arc::clone(event),
                        index: ChoiceIndex(index),
                    },
                })
            })
            .collect()
    }

    fn echo_parts(&self) -> (&'static str, Option<&str>) {
        self.source
            .choice()
            .map_or(("", None), |choice| choice_echo(&choice.echo))
    }
}

#[godot_api]
impl ReciteChoice {
    #[func]
    fn id(&self) -> GString {
        self.source
            .choice()
            .map_or_else(GString::new, |choice| choice.id.as_str().into())
    }

    #[func]
    fn source_text(&self) -> GString {
        self.source
            .choice()
            .map_or_else(GString::new, |choice| choice.source_text.as_str().into())
    }

    #[func]
    fn text(&self) -> GString {
        self.source
            .choice()
            .map_or_else(GString::new, |choice| choice.text.as_str().into())
    }

    #[func]
    fn metadata(&self) -> VarArray {
        self.source
            .choice()
            .map_or_else(VarArray::new, |choice| metadata_array(&choice.metadata))
    }

    #[func]
    fn availability(&self) -> Gd<ReciteChoiceAvailability> {
        Gd::from_object(ReciteChoiceAvailability {
            source: self.source.clone(),
        })
    }

    #[func]
    fn echo(&self) -> GString {
        self.echo_parts().0.into()
    }

    #[func]
    fn has_echo_line_id(&self) -> bool {
        self.echo_parts().1.is_some()
    }

    #[func]
    fn echo_line_id(&self) -> GString {
        self.echo_parts().1.unwrap_or_default().into()
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteChoiceAvailability {
    source: ChoiceSource,
}

#[godot_api]
impl ReciteChoiceAvailability {
    #[func]
    fn is_available(&self) -> bool {
        self.source
            .availability()
            .is_some_and(ChoiceAvailability::is_available)
    }

    #[func]
    fn has_primary_reason(&self) -> bool {
        self.source
            .availability()
            .and_then(ChoiceAvailability::primary_reason)
            .is_some()
    }

    #[func]
    fn has_reason_tree(&self) -> bool {
        self.source
            .availability()
            .and_then(ChoiceAvailability::reason_tree)
            .is_some()
    }

    #[func]
    fn primary_reason(&self) -> Option<Gd<ReciteChoiceAvailabilityReason>> {
        self.has_primary_reason()
            .then(|| ReciteChoiceAvailabilityReason::primary(&self.source))
    }

    #[func]
    fn reason_tree(&self) -> Option<Gd<ReciteChoiceAvailabilityReasonTree>> {
        self.has_reason_tree()
            .then(|| ReciteChoiceAvailabilityReasonTree::root(&self.source))
    }
}
