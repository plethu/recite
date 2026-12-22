use godot::builtin::{GString, PackedByteArray, VarArray, VarDictionary};
use godot::classes::{IRefCounted, RefCounted};
use godot::prelude::*;

use crate::adapter::AdapterError;
use crate::convert::{bytes_to_packed, error_dictionary, result_dictionary};

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ReciteOperationResult {
    base: Base<RefCounted>,
    ok: bool,
    outputs: VarArray,
    snapshot_bytes: PackedByteArray,
    error: VarDictionary,
    restore_outcome: VarDictionary,
}

#[godot_api]
impl IRefCounted for ReciteOperationResult {}

#[godot_api]
impl ReciteOperationResult {
    pub(crate) fn success(outputs: VarArray) -> Gd<Self> {
        Self::new(true, outputs, Vec::new(), None)
    }

    pub(crate) fn success_with_snapshot(snapshot_bytes: Vec<u8>) -> Gd<Self> {
        Self::new(true, VarArray::new(), snapshot_bytes, None)
    }

    /// A restore result: `outputs` is the first batch of a resumed save and
    /// empty for a fallback; `restore_outcome` describes which happened.
    pub(crate) fn restored(outputs: VarArray, restore_outcome: VarDictionary) -> Gd<Self> {
        let mut result = Self::new(true, outputs, Vec::new(), None);
        result.bind_mut().restore_outcome = restore_outcome;
        result
    }

    pub(crate) fn failure(error: AdapterError) -> Gd<Self> {
        Self::new(false, VarArray::new(), Vec::new(), Some(error))
    }

    fn new(
        ok: bool,
        outputs: VarArray,
        snapshot_bytes: Vec<u8>,
        error: Option<AdapterError>,
    ) -> Gd<Self> {
        let snapshot_bytes = bytes_to_packed(&snapshot_bytes);
        let error_dictionary = error
            .as_ref()
            .map_or_else(VarDictionary::new, error_dictionary);
        Gd::from_init_fn(|base| Self {
            base,
            ok,
            outputs,
            snapshot_bytes,
            error: error_dictionary,
            restore_outcome: VarDictionary::new(),
        })
    }

    #[func]
    pub(crate) fn is_ok(&self) -> bool {
        self.ok
    }

    #[func]
    fn outputs(&self) -> VarArray {
        self.outputs.clone()
    }

    #[func]
    fn snapshot_bytes(&self) -> PackedByteArray {
        self.snapshot_bytes.clone()
    }

    #[func]
    fn error(&self) -> VarDictionary {
        self.error.clone()
    }

    /// Empty except after a restore: `outcome` is `resumed` (with `level`,
    /// `block_id`, `prompt`, `schema_changed`, `compiler_changed`) or
    /// `fallback` (with `reason`, `required_level`, `allowed_level`,
    /// `reason_landmark`, `block_id`, `block_available`, `landmark`,
    /// `deferred_effects`, `pending_effect`, `selected_choice_history`,
    /// `locale`; keys that do not apply are nil).
    #[func]
    fn restore_outcome(&self) -> VarDictionary {
        self.restore_outcome.clone()
    }

    #[func]
    fn as_dictionary(&self) -> VarDictionary {
        let mut dictionary =
            result_dictionary(self.ok, &self.outputs, &self.snapshot_bytes, &self.error);
        dictionary.set("restore_outcome", &self.restore_outcome);
        dictionary
    }
}

#[derive(GodotClass)]
#[class(init, rename=ReciteOutput, base=RefCounted)]
pub struct ReciteOutputObject {
    base: Base<RefCounted>,
    data: VarDictionary,
}

#[godot_api]
impl IRefCounted for ReciteOutputObject {}

#[godot_api]
impl ReciteOutputObject {
    pub(crate) fn new(data: VarDictionary) -> Gd<Self> {
        Gd::from_init_fn(|base| Self { base, data })
    }

    #[func]
    fn data(&self) -> VarDictionary {
        self.data.clone()
    }

    #[func]
    fn kind(&self) -> GString {
        self.data
            .get("kind")
            .and_then(|value| value.try_to::<GString>().ok())
            .unwrap_or_default()
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ReciteAdapterError {
    base: Base<RefCounted>,
    data: VarDictionary,
}

#[godot_api]
impl IRefCounted for ReciteAdapterError {}

#[godot_api]
impl ReciteAdapterError {
    pub(crate) fn new(error: AdapterError) -> Gd<Self> {
        let data = error_dictionary(&error);
        Gd::from_init_fn(|base| Self { base, data })
    }

    #[func]
    fn data(&self) -> VarDictionary {
        self.data.clone()
    }

    #[func]
    fn code(&self) -> GString {
        self.data
            .get("code")
            .and_then(|value| value.try_to::<GString>().ok())
            .unwrap_or_default()
    }

    #[func]
    fn message(&self) -> GString {
        self.data
            .get("message")
            .and_then(|value| value.try_to::<GString>().ok())
            .unwrap_or_default()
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
