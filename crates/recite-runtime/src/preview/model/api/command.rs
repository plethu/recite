use recite_core::{ChoiceId, EffectId};

use crate::EffectAck;

use super::{PreviewConditionRequestId, PreviewConditionResult};

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewCommand {
    Advance,
    Choose {
        choice_id: ChoiceId,
    },
    /// Resolves the pending condition request with the host's result.
    Resolve {
        request_id: PreviewConditionRequestId,
        result: PreviewConditionResult,
    },
    Acknowledge {
        effect_id: EffectId,
        ack: EffectAck,
    },
    Restart,
}
