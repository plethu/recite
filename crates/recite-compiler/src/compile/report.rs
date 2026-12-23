//! Outputs of one fully checked compilation.
use recite_core::{Diagnostic, compiled::CompiledDialogue, has_errors, po::PotDocument};

/// Output of [`CompileRequest::asset`](super::CompileRequest::asset) and
/// [`compile_inputs`](super::compile_inputs).
#[derive(Clone, Debug, PartialEq)]
pub struct CompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub asset: Option<CompiledAssetOutput>,
}

impl CompileReport {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        !has_errors(&self.diagnostics) && self.asset.is_some()
    }
}

/// Result of compiling only the runtime-facing canonical MessagePack bytes.
///
/// Content errors prevent output, just as in [`CompileReport`]. This
/// operation performs complete compilation and validation without retaining
/// the compiled model or producing inspection JSON.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct MessagepackCompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub messagepack: Option<Vec<u8>>,
}

impl MessagepackCompileReport {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        !has_errors(&self.diagnostics) && self.messagepack.is_some()
    }
}

/// Compiled model after complete source and optional schema validation.
///
/// No asset bytes, inspection JSON or canonical fingerprint are produced.
/// Encode the model with the core codec to validate its compiled payload and
/// produce canonical runtime bytes. Content errors prevent output.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ModelCompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub dialogue: Option<CompiledDialogue>,
}

impl ModelCompileReport {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        !has_errors(&self.diagnostics) && self.dialogue.is_some()
    }
}

/// Runtime-facing compiled asset plus deterministic inspection output.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledAssetOutput {
    pub dialogue: CompiledDialogue,
    pub messagepack: Vec<u8>,
    pub inspection_json: String,
}

/// A runtime model and its source-owned localisation context.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CataloguedModel {
    pub dialogue: CompiledDialogue,
    pub catalogue: PotDocument,
}

/// Output of [`CompileRequest::catalogued_model`](super::CompileRequest::catalogued_model).
///
/// Source and schema errors prevent both outputs.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CataloguedModelCompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub output: Option<CataloguedModel>,
}
