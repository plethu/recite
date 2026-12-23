use super::*;
use recite_core::po::PluralArm;
impl Writer {
    pub fn update_translation(&mut self, key: &EntryKey, arm: PluralArm, text: String) {
        if !self.translation_entry_active(key) {
            return;
        }
        let Some(owner) = self
            .localisation
            .slot
            .owner_mut()
            .filter(|owner| owner.identity == key.catalogue)
        else {
            return;
        };
        let Some(mut draft) = owner.catalogue.draft(key.id) else {
            return;
        };
        let Some(form) = draft.forms.get_mut(arm.index()) else {
            return;
        };
        *form = text;
        draft.reviewed = false;
        owner.catalogue.update(key.id, draft);
        self.status = "Translation draft updated · Save to keep it.".into();
    }
    pub fn review_translation(&mut self, key: &EntryKey, reviewed: bool) {
        if !self.translation_entry_active(key) {
            return;
        }
        if let Some(owner) = self
            .localisation
            .slot
            .owner_mut()
            .filter(|owner| owner.identity == key.catalogue)
            && let Some(mut draft) = owner.catalogue.draft(key.id)
        {
            draft.reviewed = reviewed;
            owner.catalogue.update(key.id, draft);
        }
    }
    pub fn discard_translation(&mut self, key: &EntryKey) {
        if !self.translation_entry_active(key) {
            return;
        }
        if let Some(owner) = self
            .localisation
            .slot
            .owner_mut()
            .filter(|owner| owner.identity == key.catalogue)
        {
            owner.catalogue.discard(key.id);
        }
    }
}
