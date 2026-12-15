use recite_ui::UiCatalog;
use wasm_bindgen::prelude::*;

/// Recite's language server, answering one JSON-RPC message at a time.
#[wasm_bindgen]
pub struct LanguageSession {
    session: recite_lsp::Session,
}

#[wasm_bindgen]
impl LanguageSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<LanguageSession, String> {
        let catalog = UiCatalog::load_default().map_err(|error| error.to_string())?;
        Ok(Self {
            session: recite_lsp::Session::new(catalog),
        })
    }

    /// The responses and notifications the message produces, in order.
    ///
    /// # Errors
    ///
    /// The session can't go on; the caller starts another or carries on without one.
    pub fn handle(&mut self, message: &str) -> Result<Vec<String>, String> {
        self.session
            .handle(message)
            .map_err(|error| error.to_string())
    }
}
