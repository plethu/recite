use std::collections::BTreeMap;
use std::sync::Arc;

use js_sys::{Function, Object};
use recite_adapter::host_output::{HostOutputBatch, HostReloadReport, HostRestoreReport};
use recite_adapter::resume_names::parse_resume_level;
use recite_adapter::{
    AdapterResult, ReciteDialogueCatalog, ReloadOutcome, ReloadRequest, RestoreOutcome,
    SessionDriver, StartRequest,
};
use recite_core::{ChoiceId, EffectId, LineId, LocaleId, ScalarValue};
use recite_runtime::localisation::{InterpolationValues, LocaleProvider};
use recite_runtime::resume::ResumeOptions;
use recite_runtime::{DialogueEvent, DialogueSessionOptions, EffectAck, LocaleResolution};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::Dialogue;
use crate::catalog::Catalog;
use crate::conditions::JsConditions;
use crate::error::{adapter_error, output_error, recite_error};

/// One playthrough of a dialogue. Each call returns the events it produced, in order, until the
/// dialogue waits for a choice, an acknowledged effect or the end.
#[wasm_bindgen]
#[derive(Default)]
pub struct Session {
    driver: SessionDriver,
    host: HostContext,
}

/// What the game supplies to every call: how conditions evaluate and how lines are localised.
#[derive(Default)]
struct HostContext {
    conditions: BTreeMap<String, Function>,
    catalog: Option<Arc<ReciteDialogueCatalog>>,
    values: InterpolationValues,
    variant: Option<String>,
}

impl HostContext {
    fn conditions(&self) -> JsConditions<'_> {
        JsConditions {
            handlers: &self.conditions,
        }
    }

    fn resolution(&self) -> LocaleResolution<'_> {
        let resolution = LocaleResolution::new().with_values(&self.values);
        let resolution = match self.catalog.as_deref() {
            Some(catalog) => resolution.with_provider(catalog as &dyn LocaleProvider),
            None => resolution,
        };
        match self.variant.as_deref() {
            Some(variant) => resolution.with_variant(variant),
            None => resolution,
        }
    }
}

#[derive(Serialize)]
struct Restored<'a> {
    report: HostRestoreReport<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<HostOutputBatch>,
}

#[derive(Serialize)]
struct Reloaded<'a> {
    report: HostReloadReport<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<HostOutputBatch>,
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates the condition `name` with `handler`, replacing any earlier handler for it.
    #[wasm_bindgen(js_name = onCondition)]
    pub fn on_condition(
        &mut self,
        name: String,
        #[wasm_bindgen(unchecked_param_type = "ConditionHandler")] handler: Function,
    ) {
        self.host.conditions.insert(name, handler);
    }

    /// Looks lines up in `catalog` from the next call on; `undefined` returns to source text.
    #[wasm_bindgen(js_name = setCatalog)]
    pub fn set_catalog(&mut self, catalog: Option<Catalog>) {
        self.host.catalog = catalog.map(|catalog| catalog.translations);
    }

    /// Chooses a grammatical variant, such as `formal`, for translated lines.
    #[wasm_bindgen(js_name = setLocaleVariant)]
    pub fn set_locale_variant(&mut self, variant: Option<String>) {
        self.host.variant = variant;
    }

    /// Replaces the values that `{name}` placeholders read: strings, numbers, bigints or booleans.
    #[wasm_bindgen(js_name = setValues)]
    pub fn set_values(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "InterpolationValues")] values: &Object,
    ) -> Result<(), JsValue> {
        let mut parsed = InterpolationValues::new();
        for entry in Object::entries(values) {
            let entry = js_sys::Array::from(&entry);
            let name = entry.get(0).as_string().unwrap_or_default();
            let value = scalar(&name, &entry.get(1))?;
            parsed.insert(name, value);
        }
        self.host.values = parsed;
        Ok(())
    }

    /// Starts `dialogue` at `block` in `locale`. An empty block starts at the first block and an
    /// empty locale plays the source text, as in the C ABI.
    #[wasm_bindgen(unchecked_return_type = "OutputBatch")]
    pub fn start(
        &mut self,
        dialogue: &Dialogue,
        block: &str,
        locale: &str,
    ) -> Result<JsValue, JsValue> {
        let mut options = DialogueSessionOptions::new();
        if !locale.is_empty() {
            let locale = LocaleId::new(locale)
                .map_err(|error| recite_error("localisation_error", &error.to_string()))?;
            options = options.with_locale(locale);
        }
        let mut request = StartRequest::new(&dialogue.loaded);
        request.block_id = (!block.is_empty()).then_some(block);
        request.options = options;
        batch(
            self.driver
                .start(request, &self.host.conditions(), self.host.resolution()),
        )
    }

    /// Picks a choice from the prompt the session is waiting on.
    #[wasm_bindgen(unchecked_return_type = "OutputBatch")]
    pub fn choose(&mut self, choice: &str) -> Result<JsValue, JsValue> {
        let choice = ChoiceId::new(choice)
            .map_err(|error| recite_error("invalid_choice_error", &error.to_string()))?;
        batch(
            self.driver
                .select_choice(choice, &self.host.conditions(), self.host.resolution()),
        )
    }

    /// Checks the waiting prompt's conditions again, for after the game changes state the prompt
    /// may depend on, and returns the prompt with the availability they give now.
    #[wasm_bindgen(js_name = recheckPrompt, unchecked_return_type = "OutputBatch")]
    pub fn recheck_prompt(&mut self) -> Result<JsValue, JsValue> {
        batch(
            self.driver
                .recheck_prompt(&self.host.conditions(), self.host.resolution()),
        )
    }

    /// Reports that the game finished the blocking effect `effect`, or failed it with `failure`.
    #[wasm_bindgen(js_name = acknowledgeEffect, unchecked_return_type = "OutputBatch")]
    pub fn acknowledge_effect(
        &mut self,
        effect: &str,
        failure: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let effect = EffectId::new(effect)
            .map_err(|error| recite_error("effect_acknowledgement_error", &error.to_string()))?;
        let ack = failure.map_or(EffectAck::Completed, |reason| EffectAck::Failed { reason });
        batch(self.driver.acknowledge_effect(
            effect,
            ack,
            &self.host.conditions(),
            self.host.resolution(),
        ))
    }

    /// The session as save data, for the game to keep in its own save.
    pub fn snapshot(&self) -> Result<Vec<u8>, JsValue> {
        self.driver
            .snapshot()
            .map_err(|error| adapter_error(&error))
    }

    /// Resumes a save against `dialogue`, which may be a patched revision of the one it was
    /// made with, accepting changes up to `max_level` (`exact`, `unchanged_block`,
    /// `text_edited` or `relocated`). Returns the report, and the output when it resumed.
    #[wasm_bindgen(unchecked_return_type = "Restored")]
    pub fn restore(
        &mut self,
        dialogue: &Dialogue,
        save: &[u8],
        #[wasm_bindgen(unchecked_param_type = "ResumeLevel | undefined")] max_level: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let mut options = ResumeOptions::new();
        if let Some(name) = max_level {
            let level = parse_resume_level(&name).ok_or_else(|| {
                recite_error(
                    "validation_error",
                    &format!("unknown resume level `{name}`"),
                )
            })?;
            options = options.with_max_level(level);
        }
        let outcome = self
            .driver
            .restore(
                &dialogue.loaded,
                save,
                &options,
                &self.host.conditions(),
                self.host.resolution(),
            )
            .map_err(|error| adapter_error(&error))?;
        let restored = match outcome {
            RestoreOutcome::Resumed { report, output } => to_js(&Restored {
                report: HostRestoreReport::resumed(&report),
                output: Some(HostOutputBatch::new(output)),
            }),
            RestoreOutcome::Fallback(fallback) => to_js(&Restored {
                report: HostRestoreReport::fallback(&fallback),
                output: None,
            }),
            _ => {
                return Err(recite_error(
                    "save_load_incompatibility_error",
                    "unsupported restore outcome",
                ));
            }
        };
        restored.map_err(|error| output_error(&error))
    }

    /// Continues from the same line using `dialogue`, a rebuilt revision of the one playing.
    /// `shown_lines` holds the IDs of the lines on screen. When it reloads, the output has those
    /// lines and the waiting prompt as they read now, so replace the text of the same IDs.
    /// Otherwise the session keeps playing the revision it had. Effects are never sent again.
    #[wasm_bindgen(unchecked_return_type = "Reloaded")]
    pub fn reload(
        &mut self,
        dialogue: &Dialogue,
        shown_lines: Option<Vec<String>>,
    ) -> Result<JsValue, JsValue> {
        let shown_lines = shown_lines
            .unwrap_or_default()
            .into_iter()
            .map(LineId::new)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| recite_error("validation_error", &error.to_string()))?;
        let mut request = ReloadRequest::new(&dialogue.loaded);
        request.shown_lines = &shown_lines;
        let outcome = self
            .driver
            .reload(request, &self.host.conditions(), self.host.resolution())
            .map_err(|error| adapter_error(&error))?;
        let report = HostReloadReport::new(&outcome);
        let output = match &outcome {
            ReloadOutcome::Reloaded { output, .. } => Some(HostOutputBatch::new(output.clone())),
            _ => None,
        };
        to_js(&Reloaded { report, output }).map_err(|error| output_error(&error))
    }

    /// Ends the playthrough, so the session can start another.
    pub fn end(&mut self) -> Result<(), JsValue> {
        self.driver
            .end_session()
            .map_err(|error| adapter_error(&error))
    }

    #[wasm_bindgen(getter)]
    pub fn active(&self) -> bool {
        self.driver.has_active_session()
    }
}

pub(crate) fn to_js<T: Serialize + ?Sized>(
    value: &T,
) -> Result<JsValue, serde_wasm_bindgen::Error> {
    value.serialize(&serde_wasm_bindgen::Serializer::json_compatible())
}

fn batch(events: AdapterResult<Vec<DialogueEvent>>) -> Result<JsValue, JsValue> {
    let events = events.map_err(|error| adapter_error(&error))?;
    to_js(&HostOutputBatch::new(events)).map_err(|error| output_error(&error))
}

fn scalar(name: &str, value: &JsValue) -> Result<ScalarValue, JsValue> {
    let invalid = |reason: &str| {
        recite_error(
            "validation_error",
            &format!("interpolation value `{name}` {reason}"),
        )
    };
    if let Some(text) = value.as_string() {
        return Ok(ScalarValue::String(text));
    }
    if let Some(flag) = value.as_bool() {
        return Ok(ScalarValue::Boolean(flag));
    }
    if value.is_bigint() {
        let integer = i64::try_from(value.clone())
            .map_err(|_| invalid("is a bigint outside the 64-bit integer range"))?;
        return Ok(ScalarValue::Integer(integer));
    }
    let Some(number) = value.as_f64() else {
        return Err(invalid("must be a string, number, bigint or boolean"));
    };
    if !number.is_finite() {
        return Err(invalid("must be a finite number"));
    }
    // A number holding an exact integer reads as one, so plural rules and `{count}` see `3`.
    if js_sys::Number::is_safe_integer(value) {
        let integer = js_sys::BigInt::new(value)
            .ok()
            .and_then(|integer| i64::try_from(JsValue::from(integer)).ok())
            .ok_or_else(|| invalid("could not be read as an integer"))?;
        return Ok(ScalarValue::Integer(integer));
    }
    Ok(ScalarValue::Float(number))
}
