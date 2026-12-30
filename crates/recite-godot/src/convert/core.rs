use godot::builtin::{PackedByteArray, VarArray, VarDictionary, Variant};
use godot::prelude::ToGodot;
use recite_runtime::DialogueArgument;

use crate::adapter::{AdapterError, ReciteOutput};

use super::effects::effects_array;
use super::line::{choices_array, line_dictionary};

pub(crate) fn result_dictionary(
    ok: bool,
    outputs: &VarArray,
    snapshot_bytes: &PackedByteArray,
    error: &VarDictionary,
) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("ok", ok);
    set_variant(&mut dictionary, "outputs", outputs.to_variant());
    set_variant(
        &mut dictionary,
        "snapshot_bytes",
        snapshot_bytes.to_variant(),
    );
    set_variant(&mut dictionary, "error", error.to_variant());
    dictionary
}

pub(crate) fn outputs_array<'a>(outputs: impl IntoIterator<Item = &'a ReciteOutput>) -> VarArray {
    let mut array = VarArray::new();
    for output in outputs {
        push_variant(&mut array, output_dictionary(output).to_variant());
    }
    array
}

pub(crate) const fn output_kind(output: &ReciteOutput) -> &'static str {
    match output {
        ReciteOutput::Line(_) => "line",
        ReciteOutput::Prompt { .. } => "prompt",
        ReciteOutput::Effect(_) => "effect",
        ReciteOutput::End { .. } => "end",
    }
}

pub(crate) fn output_dictionary(output: &ReciteOutput) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("kind", output_kind(output));
    match output {
        ReciteOutput::Line(line) => {
            set_variant(&mut dictionary, "line", line_dictionary(line).to_variant());
        }
        ReciteOutput::Prompt { line, choices } => {
            set_variant(
                &mut dictionary,
                "line",
                line.as_ref()
                    .map_or_else(Variant::nil, |line| line_dictionary(line).to_variant()),
            );
            set_variant(
                &mut dictionary,
                "choices",
                choices_array(choices).to_variant(),
            );
        }
        ReciteOutput::Effect(effect) => {
            set_variant(
                &mut dictionary,
                "effect",
                super::effects::effect_dictionary(effect).to_variant(),
            );
        }
        ReciteOutput::End { deferred_effects } => {
            set_variant(
                &mut dictionary,
                "deferred_effects",
                effects_array(deferred_effects).to_variant(),
            );
        }
    }
    dictionary
}

pub(crate) fn error_dictionary(error: &AdapterError) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("kind", format!("{:?}", error.kind()));
    dictionary.set("code", error.code());
    dictionary.set("message", error.message());
    dictionary
}

pub(crate) fn bytes_to_packed(bytes: &[u8]) -> PackedByteArray {
    PackedByteArray::from(bytes)
}

pub(crate) fn argument_dictionary(value: &DialogueArgument) -> VarDictionary {
    super::values::argument_dictionary(value)
}

pub(super) fn set_variant(dictionary: &mut VarDictionary, key: &str, value: Variant) {
    dictionary.set(key, &value);
}

pub(super) fn push_variant(array: &mut VarArray, value: Variant) {
    array.push(&value);
}
