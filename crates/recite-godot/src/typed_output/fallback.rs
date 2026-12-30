use std::sync::Arc;

use godot::builtin::PackedStringArray;
use godot::prelude::*;
use recite_adapter::resume_names::{fallback_reason_landmark, fallback_reason_name};
use recite_runtime::resume::ResumeFallback;

use crate::convert::{fallback_levels, landmark_dictionary, selected_choice_history};

use super::effect::ReciteEffect;

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub(crate) struct ReciteResumeFallback {
    fallback: Arc<ResumeFallback>,
}

impl ReciteResumeFallback {
    pub(crate) fn new(fallback: &Arc<ResumeFallback>) -> Gd<Self> {
        Gd::from_object(Self {
            fallback: Arc::clone(fallback),
        })
    }
}

#[godot_api]
impl ReciteResumeFallback {
    #[func]
    fn outcome(&self) -> GString {
        "fallback".into()
    }

    #[func]
    fn reason(&self) -> GString {
        fallback_reason_name(&self.fallback.reason).into()
    }

    #[func]
    fn has_required_level(&self) -> bool {
        fallback_levels(&self.fallback.reason).is_some()
    }

    #[func]
    fn required_level(&self) -> GString {
        fallback_levels(&self.fallback.reason)
            .map_or("", |(required, _)| required)
            .into()
    }

    #[func]
    fn has_allowed_level(&self) -> bool {
        fallback_levels(&self.fallback.reason).is_some()
    }

    #[func]
    fn allowed_level(&self) -> GString {
        fallback_levels(&self.fallback.reason)
            .map_or("", |(_, allowed)| allowed)
            .into()
    }

    #[func]
    fn has_reason_landmark(&self) -> bool {
        fallback_reason_landmark(&self.fallback.reason).is_some()
    }

    #[func]
    fn reason_landmark(&self) -> VarDictionary {
        fallback_reason_landmark(&self.fallback.reason)
            .map_or_else(VarDictionary::new, landmark_dictionary)
    }

    #[func]
    fn block_id(&self) -> GString {
        self.fallback.block_id.as_str().into()
    }

    #[func]
    fn block_available(&self) -> bool {
        self.fallback.block_available
    }

    #[func]
    fn has_landmark(&self) -> bool {
        self.fallback.landmark.is_some()
    }

    #[func]
    fn landmark(&self) -> VarDictionary {
        self.fallback
            .landmark
            .as_ref()
            .map_or_else(VarDictionary::new, landmark_dictionary)
    }

    #[func]
    fn deferred_effects(&self) -> Array<Gd<ReciteEffect>> {
        ReciteEffect::fallback_deferred(&self.fallback)
    }

    #[func]
    fn pending_effect(&self) -> Option<Gd<ReciteEffect>> {
        ReciteEffect::fallback_pending(&self.fallback)
    }

    #[func]
    fn selected_choice_history(&self) -> PackedStringArray {
        selected_choice_history(&self.fallback)
    }

    #[func]
    fn has_locale(&self) -> bool {
        self.fallback.locale.is_some()
    }

    #[func]
    fn locale(&self) -> GString {
        self.fallback
            .locale
            .as_ref()
            .map_or_else(GString::new, |locale| locale.as_str().into())
    }
}
