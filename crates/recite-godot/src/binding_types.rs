use std::sync::Arc;

use godot::builtin::{GString, PackedByteArray, VarArray, VarDictionary};
use godot::classes::{IRefCounted, RefCounted};
use godot::prelude::*;
use recite_runtime::resume::{ResumeFallback, ResumeReport};

use crate::adapter::{AdapterError, ReciteOutput};
use crate::convert::{
    bytes_to_packed, error_dictionary, fallback_dictionary, output_dictionary, output_kind,
    outputs_array, result_dictionary, resumed_dictionary,
};
use crate::typed_output::{
    ReciteEffect, ReciteEnding, ReciteLine, RecitePrompt, ReciteResumeFallback,
};

#[derive(Default)]
enum OperationOutcome {
    #[default]
    Empty,
    Outputs(Vec<Arc<ReciteOutput>>),
    Snapshot(Vec<u8>),
    Resumed {
        outputs: Vec<Arc<ReciteOutput>>,
        report: ResumeReport,
    },
    Fallback(Arc<ResumeFallback>),
    Error(Arc<AdapterError>),
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ReciteOperationResult {
    base: Base<RefCounted>,
    outcome: OperationOutcome,
}

#[godot_api]
impl IRefCounted for ReciteOperationResult {}

#[godot_api]
impl ReciteOperationResult {
    pub(crate) fn success(outputs: Vec<Arc<ReciteOutput>>) -> Gd<Self> {
        Self::new(OperationOutcome::Outputs(outputs))
    }

    pub(crate) fn success_with_snapshot(snapshot_bytes: Vec<u8>) -> Gd<Self> {
        Self::new(OperationOutcome::Snapshot(snapshot_bytes))
    }

    pub(crate) fn resumed(outputs: Vec<Arc<ReciteOutput>>, report: ResumeReport) -> Gd<Self> {
        Self::new(OperationOutcome::Resumed { outputs, report })
    }

    pub(crate) fn fallback(fallback: Box<ResumeFallback>) -> Gd<Self> {
        Self::new(OperationOutcome::Fallback(Arc::from(fallback)))
    }

    pub(crate) fn failure(error: impl Into<Arc<AdapterError>>) -> Gd<Self> {
        Self::new(OperationOutcome::Error(error.into()))
    }

    fn new(outcome: OperationOutcome) -> Gd<Self> {
        Gd::from_init_fn(|base| Self { base, outcome })
    }

    #[func]
    pub(crate) fn is_ok(&self) -> bool {
        !matches!(
            self.outcome,
            OperationOutcome::Empty | OperationOutcome::Error(_)
        )
    }

    #[func]
    fn outputs(&self) -> VarArray {
        match &self.outcome {
            OperationOutcome::Outputs(outputs) | OperationOutcome::Resumed { outputs, .. } => {
                outputs_array(outputs.iter().map(Arc::as_ref))
            }
            _ => VarArray::new(),
        }
    }

    #[func]
    fn typed_outputs(&self) -> Array<Gd<ReciteOutputObject>> {
        match &self.outcome {
            OperationOutcome::Outputs(outputs) | OperationOutcome::Resumed { outputs, .. } => {
                outputs
                    .iter()
                    .cloned()
                    .map(ReciteOutputObject::new)
                    .collect()
            }
            _ => Array::new(),
        }
    }

    #[func]
    fn resume_fallback(&self) -> Option<Gd<ReciteResumeFallback>> {
        match &self.outcome {
            OperationOutcome::Fallback(fallback) => Some(ReciteResumeFallback::new(fallback)),
            _ => None,
        }
    }

    #[func]
    fn snapshot_bytes(&self) -> PackedByteArray {
        match &self.outcome {
            OperationOutcome::Snapshot(bytes) => bytes_to_packed(bytes),
            _ => PackedByteArray::new(),
        }
    }

    #[func]
    fn error(&self) -> VarDictionary {
        match &self.outcome {
            OperationOutcome::Error(error) => error_dictionary(error),
            _ => VarDictionary::new(),
        }
    }

    /// Empty except after a restore: `outcome` is `resumed` (with `level`,
    /// `block_id`, `prompt`, `schema_changed`, `compiler_changed`) or
    /// `fallback` (with `reason`, `required_level`, `allowed_level`,
    /// `reason_landmark`, `block_id`, `block_available`, `landmark`,
    /// `deferred_effects`, `pending_effect`, `selected_choice_history`,
    /// `locale`; keys that do not apply are nil).
    #[func]
    fn restore_outcome(&self) -> VarDictionary {
        match &self.outcome {
            OperationOutcome::Resumed { report, .. } => resumed_dictionary(report),
            OperationOutcome::Fallback(fallback) => fallback_dictionary(fallback),
            _ => VarDictionary::new(),
        }
    }

    #[func]
    fn as_dictionary(&self) -> VarDictionary {
        let mut dictionary = result_dictionary(
            self.is_ok(),
            &self.outputs(),
            &self.snapshot_bytes(),
            &self.error(),
        );
        dictionary.set("restore_outcome", &self.restore_outcome());
        dictionary
    }
}

#[derive(GodotClass)]
#[class(init, rename=ReciteOutput, base=RefCounted)]
pub struct ReciteOutputObject {
    base: Base<RefCounted>,
    output: Option<Arc<ReciteOutput>>,
}

#[godot_api]
impl IRefCounted for ReciteOutputObject {}

#[godot_api]
impl ReciteOutputObject {
    pub(crate) fn new(output: Arc<ReciteOutput>) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            base,
            output: Some(output),
        })
    }

    #[func]
    fn data(&self) -> VarDictionary {
        self.output
            .as_deref()
            .map_or_else(VarDictionary::new, output_dictionary)
    }

    #[func]
    fn kind(&self) -> GString {
        self.output
            .as_deref()
            .map_or_else(GString::new, |output| GString::from(output_kind(output)))
    }

    #[func]
    fn as_line(&self) -> Option<Gd<ReciteLine>> {
        ReciteLine::from_event(self.output.as_ref()?)
    }

    #[func]
    fn as_prompt(&self) -> Option<Gd<RecitePrompt>> {
        RecitePrompt::from_event(self.output.as_ref()?)
    }

    #[func]
    fn as_effect(&self) -> Option<Gd<ReciteEffect>> {
        ReciteEffect::from_event(self.output.as_ref()?)
    }

    #[func]
    fn as_ending(&self) -> Option<Gd<ReciteEnding>> {
        ReciteEnding::from_event(self.output.as_ref()?)
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ReciteAdapterError {
    base: Base<RefCounted>,
    error: Option<Arc<AdapterError>>,
}

#[godot_api]
impl IRefCounted for ReciteAdapterError {}

#[godot_api]
impl ReciteAdapterError {
    pub(crate) fn new(error: Arc<AdapterError>) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            base,
            error: Some(error),
        })
    }

    #[func]
    fn data(&self) -> VarDictionary {
        self.error
            .as_deref()
            .map_or_else(VarDictionary::new, error_dictionary)
    }

    #[func]
    fn code(&self) -> GString {
        self.error
            .as_deref()
            .map_or_else(GString::new, |error| GString::from(error.code()))
    }

    #[func]
    fn message(&self) -> GString {
        self.error
            .as_deref()
            .map_or_else(GString::new, |error| GString::from(error.message()))
    }
}

/// Explicit failure returned by a Godot condition callable.
/// Boolean and enum string results retain their existing meaning.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ReciteConditionFailure {
    base: Base<RefCounted>,
    #[var]
    message: GString,
}

#[godot_api]
impl IRefCounted for ReciteConditionFailure {}

#[godot_api]
impl ReciteConditionFailure {
    pub(crate) fn reason(&self) -> String {
        let reason = self.message.to_string();
        if reason.is_empty() {
            "condition callable reported failure".to_owned()
        } else {
            reason
        }
    }
}
