//! Model and translation template from one fully checked compilation.
use recite_core::{Diagnostic, compiled::CompiledDialogue, po::PotDocument};

/// A runtime model and its source-owned localisation context.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CataloguedModel {
    pub dialogue: CompiledDialogue,
    pub catalogue: PotDocument,
}

/// Output of [`CompileRequest::catalogued_model`](super::CompileRequest::catalogued_model).
///
/// Complete source/schema diagnostics prevent both outputs.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CataloguedModelCompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub output: Option<CataloguedModel>,
}
