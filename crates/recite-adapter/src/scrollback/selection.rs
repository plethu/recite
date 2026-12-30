use recite_core::{ChoiceId, compiled::CompiledAssetId};
use recite_runtime::{DialogueContext, DialogueEvent, LocaleResolution};

use crate::{AdapterError, AdapterErrorKind, AdapterResult, SessionDriver};

/// A selection committed by [`SessionDriver::select_choice_for_scrollback`].
/// Move it into the corresponding response when the host confirms presentation.
#[derive(Debug)]
pub struct AcceptedChoice {
    pub(super) asset: CompiledAssetId,
    pub(super) id: ChoiceId,
}

impl SessionDriver {
    /// Select through the normal transactional driver and keep proof of acceptance
    /// for scrollback. Capture the displayed response from the shown prompt before
    /// calling this method. Subsequent events can already contain the next prompt.
    pub fn select_choice_for_scrollback(
        &mut self,
        id: ChoiceId,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<(AcceptedChoice, Vec<DialogueEvent>)> {
        let asset = self
            .active_asset()
            .ok_or_else(|| AdapterError::new(AdapterErrorKind::NoActiveSession))?
            .dialogue()
            .header
            .asset_id
            .clone();
        let events = self.select_choice(id.clone(), context, resolution)?;
        Ok((AcceptedChoice { asset, id }, events))
    }
}
