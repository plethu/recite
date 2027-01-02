//! Runtime-only host for compiled Recite dialogue in browsers and other JavaScript runtimes.
//!
//! Sessions follow `recite-adapter`'s rules, and every call returns the shared host output model
//! as plain JavaScript objects, the same shape the C ABI encodes. There is no compiler: games load
//! `.recitec` files built ahead of time.

mod catalog;
mod conditions;
mod error;
mod session;

use recite_adapter::host_output::HostCalls;
use recite_adapter::{AdapterError, LoadedDialogue};
use recite_core::compiled::decode_compiled_dialogue_messagepack;
use wasm_bindgen::prelude::*;

pub use catalog::Catalog;
pub use session::Session;

use error::{adapter_error, output_error};
use session::to_js;

#[wasm_bindgen(typescript_custom_section)]
const OUTPUT_TYPES: &str = include_str!("../types/output.d.ts");

#[wasm_bindgen(typescript_custom_section)]
const SESSION_TYPES: &str = r#"
/** A restored save's report, and its output when it resumed. */
export type Restored = { report: RestoreReport, output?: OutputBatch };
/** How a reload went, and what the game is showing as it reads now when it reloaded. */
export type Reloaded = { report: ReloadReport, output?: OutputBatch };
/** Evaluates a condition: a boolean, or the name of a schema enum variant. Throw to fail it. */
export type ConditionHandler = (args: Array<TaggedValue>) => boolean | string;
/** Values `{name}` placeholders read. Whole numbers read as integers. */
export type InterpolationValues = Record<string, string | number | bigint | boolean>;
/** How far a patched dialogue may differ from the one a save was made with. */
export type ResumeLevel = "exact" | "unchanged_block" | "text_edited" | "relocated";
"#;

/// A compiled `.recitec` asset, shared by every session that plays it.
#[wasm_bindgen]
pub struct Dialogue {
    loaded: LoadedDialogue,
}

#[wasm_bindgen]
impl Dialogue {
    /// Reads a compiled asset, refusing one built for an incompatible format.
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, JsValue> {
        decode_compiled_dialogue_messagepack(bytes)
            .map_err(AdapterError::from)
            .and_then(LoadedDialogue::new)
            .map(|loaded| Self { loaded })
            .map_err(|error| adapter_error(&error))
    }

    #[wasm_bindgen(getter, js_name = assetId)]
    pub fn asset_id(&self) -> String {
        self.loaded.asset_id().to_owned()
    }

    /// Identifies the compiled content, so a game can tell which revision a save came from.
    #[wasm_bindgen(getter, js_name = contentIdentity)]
    pub fn content_identity(&self) -> Result<String, JsValue> {
        self.loaded
            .content_identity()
            .map_err(|error| adapter_error(&error))
    }

    /// Every use of an effect or condition in the dialogue.
    #[wasm_bindgen(unchecked_return_type = "DialogueCalls")]
    pub fn calls(&self) -> Result<JsValue, JsValue> {
        let calls =
            HostCalls::new(self.loaded.dialogue()).map_err(|error| adapter_error(&error))?;
        to_js(&calls).map_err(|error| output_error(&error))
    }
}
