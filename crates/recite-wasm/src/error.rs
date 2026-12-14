use recite_adapter::AdapterError;
use wasm_bindgen::prelude::*;

/// Every failure reaches JavaScript as an `Error` named `ReciteError`, with the adapter's stable
/// error code in `code`, the same codes the engine adapters report.
pub(crate) fn recite_error(code: &str, message: &str) -> JsValue {
    let error = js_sys::Error::new(message);
    error.set_name("ReciteError");
    error.unchecked_ref::<ReciteError>().set_code(code);
    error.into()
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = js_sys::Error)]
    type ReciteError;

    #[wasm_bindgen(method, setter)]
    fn set_code(this: &ReciteError, code: &str);
}

pub(crate) fn adapter_error(error: &AdapterError) -> JsValue {
    recite_error(error.code(), &error.to_string())
}

pub(crate) fn output_error(error: &serde_wasm_bindgen::Error) -> JsValue {
    recite_error(
        "dialogue_fault_error",
        &format!("output could not be converted for JavaScript: {error}"),
    )
}
