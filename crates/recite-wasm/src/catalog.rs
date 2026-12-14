use std::sync::Arc;

use recite_adapter::ReciteDialogueCatalog;
use recite_core::LocaleId;
use wasm_bindgen::prelude::*;

use crate::error::{adapter_error, recite_error};

/// Translations a session looks lines up in, read from the PO files translators deliver.
#[wasm_bindgen]
#[derive(Default)]
pub struct Catalog {
    pub(crate) translations: Arc<ReciteDialogueCatalog>,
}

#[wasm_bindgen]
impl Catalog {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges one locale's PO document. Fuzzy and obsolete entries are left out, and a document
    /// that conflicts with what's already loaded changes nothing.
    #[wasm_bindgen(js_name = addPo)]
    pub fn add_po(&mut self, locale: &str, po: &str) -> Result<(), JsValue> {
        let locale = LocaleId::new(locale)
            .map_err(|error| recite_error("localisation_error", &error.to_string()))?;
        Arc::make_mut(&mut self.translations)
            .import_po(&locale, "catalogue.po", po)
            .map_err(|error| adapter_error(&error))
    }
}
