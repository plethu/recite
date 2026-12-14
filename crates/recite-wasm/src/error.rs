use recite_adapter::AdapterError;
use wasm_bindgen::prelude::*;

/// Every failure reaches JavaScript as an `Error` named `ReciteError`, with the adapter's stable
/// error code in `code`, the same codes the engine adapters report.
pub(crate) fn recite_error(code: &str, message: &str) -> JsValue {
    error_with_code(code, message)
}

#[wasm_bindgen(inline_js = "export function error_with_code(code, message) {
  const error = new Error(message);
  error.name = 'ReciteError';
  error.code = code;
  return error;
}")]
extern "C" {
    fn error_with_code(code: &str, message: &str) -> JsValue;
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
