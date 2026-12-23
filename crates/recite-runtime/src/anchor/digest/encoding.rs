//! Canonical byte encoding of compiled rows for revision-independent digests.

use recite_core::{
    ScalarValue,
    ast::InterpolationType,
    compiled::{
        CompiledArgument, CompiledConditionExpression, CompiledInterpolationBinding,
        CompiledInterpolationMode,
    },
};

use super::Digest;

/// Hashes in blocks this long, because the hasher is slow over a few bytes at a time.
const BUFFERED: usize = 1024;

pub(super) struct Encoding {
    hasher: blake3::Hasher,
    buffer: [u8; BUFFERED],
    filled: usize,
}

impl Default for Encoding {
    fn default() -> Self {
        Self {
            hasher: blake3::Hasher::new(),
            buffer: [0; BUFFERED],
            filled: 0,
        }
    }
}

impl Encoding {
    pub(super) fn update(&mut self, bytes: &[u8]) {
        if bytes.len() > BUFFERED - self.filled {
            self.hasher.update(&self.buffer[..self.filled]);
            self.filled = 0;
        }
        if bytes.len() > BUFFERED {
            self.hasher.update(bytes);
            return;
        }
        let end = self.filled + bytes.len();
        self.buffer[self.filled..end].copy_from_slice(bytes);
        self.filled = end;
    }

    pub(super) fn digest(mut self) -> Digest {
        self.hasher.update(&self.buffer[..self.filled]);
        Digest(*self.hasher.finalize().as_bytes())
    }
}

pub(crate) fn condition_digest(condition: &CompiledConditionExpression) -> Digest {
    let mut encoding = Encoding::default();
    write_condition(&mut encoding, condition);
    encoding.digest()
}

pub(crate) fn call_digest(function: &str, arguments: &[CompiledArgument]) -> Digest {
    let mut encoding = Encoding::default();
    write_call(&mut encoding, function, arguments);
    encoding.digest()
}

pub(crate) fn arguments_digest(arguments: &[CompiledArgument]) -> Digest {
    let mut encoding = Encoding::default();
    write_arguments(&mut encoding, arguments);
    encoding.digest()
}

pub(super) fn write_condition(encoding: &mut Encoding, condition: &CompiledConditionExpression) {
    match condition {
        CompiledConditionExpression::Call(call) => {
            write_tag(encoding, b"call");
            write_call(encoding, &call.function, &call.args);
        }
        CompiledConditionExpression::And(terms) => {
            write_tag(encoding, b"and");
            write_len(encoding, terms.len());
            for term in terms {
                write_condition(encoding, term);
            }
        }
        CompiledConditionExpression::Or(terms) => {
            write_tag(encoding, b"or");
            write_len(encoding, terms.len());
            for term in terms {
                write_condition(encoding, term);
            }
        }
        CompiledConditionExpression::Not(term) => {
            write_tag(encoding, b"not");
            write_condition(encoding, term);
        }
    }
}

pub(super) fn write_call(encoding: &mut Encoding, function: &str, arguments: &[CompiledArgument]) {
    write_str(encoding, function);
    write_arguments(encoding, arguments);
}

pub(super) fn write_arguments(encoding: &mut Encoding, arguments: &[CompiledArgument]) {
    write_len(encoding, arguments.len());
    for argument in arguments {
        match argument {
            CompiledArgument::Identifier(identifier) => {
                write_tag(encoding, b"identifier");
                write_str(encoding, identifier);
            }
            CompiledArgument::Value(value) => {
                write_tag(encoding, b"value");
                write_scalar(encoding, value);
            }
        }
    }
}

pub(super) fn write_scalar(encoding: &mut Encoding, value: &ScalarValue) {
    match value {
        ScalarValue::String(value) => {
            write_tag(encoding, b"string");
            write_str(encoding, value);
        }
        ScalarValue::Integer(value) => {
            write_tag(encoding, b"integer");
            encoding.update(&value.to_le_bytes());
        }
        ScalarValue::Float(value) => {
            write_tag(encoding, b"float");
            encoding.update(&value.to_bits().to_le_bytes());
        }
        ScalarValue::Boolean(value) => {
            write_tag(encoding, b"boolean");
            encoding.update(&[u8::from(*value)]);
        }
    }
}

pub(super) fn write_bindings(encoding: &mut Encoding, bindings: &[CompiledInterpolationBinding]) {
    write_len(encoding, bindings.len());
    for binding in bindings {
        write_str(encoding, &binding.name);
        write_str(encoding, &binding.value);
        write_tag(
            encoding,
            match binding.value_type {
                InterpolationType::String => b"string",
                InterpolationType::Integer => b"integer",
                InterpolationType::Float => b"float",
                InterpolationType::Boolean => b"boolean",
            },
        );
    }
}

pub(super) fn write_interpolation_mode(encoding: &mut Encoding, mode: CompiledInterpolationMode) {
    write_tag(
        encoding,
        match mode {
            CompiledInterpolationMode::Current => b"current",
            CompiledInterpolationMode::Legacy => b"legacy",
        },
    );
}

pub(super) fn write_optional_str(encoding: &mut Encoding, value: Option<&str>) {
    match value {
        Some(value) => {
            write_tag(encoding, b"some");
            write_str(encoding, value);
        }
        None => write_tag(encoding, b"none"),
    }
}

pub(super) fn write_tag(encoding: &mut Encoding, tag: &[u8]) {
    write_bytes(encoding, tag);
}

pub(super) fn write_str(encoding: &mut Encoding, value: &str) {
    write_bytes(encoding, value.as_bytes());
}

pub(super) fn write_bytes(encoding: &mut Encoding, bytes: &[u8]) {
    write_len(encoding, bytes.len());
    encoding.update(bytes);
}

pub(super) fn write_u32(encoding: &mut Encoding, value: u32) {
    encoding.update(&value.to_le_bytes());
}

pub(super) fn write_len(encoding: &mut Encoding, len: usize) {
    encoding.update(&(len as u64).to_le_bytes());
}

#[cfg(test)]
mod tests;
