use recite_core::{
    Diagnostic,
    compiled::{
        CompiledAssetId, CompiledDialogue, CompiledValueError, CompilerVersion, SchemaFingerprint,
        SourceMapId,
    },
    schema::ProjectSchema,
};

use super::{
    CompileError,
    catalogue::{CataloguedModel, CataloguedModelCompileReport},
    lowered::LoweredInput,
    pipeline::{Input, PipelineReport, compile_inputs_with_output},
};
use crate::{
    authoring::{BuildInputKind, BuildRequest},
    wire::{serialize_inspection_json, serialize_messagepack},
};

/// Raw source input for one file in a compiler invocation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompileInput {
    pub path: String,
    pub source: String,
}

impl CompileInput {
    #[must_use]
    pub fn new(path: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            source: source.into(),
        }
    }
}

/// Options that become part of the v0 compiled asset header.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompileOptions {
    pub compiler_version: CompilerVersion,
    pub asset_id: CompiledAssetId,
    pub source_map_id: SourceMapId,
    pub schema_fingerprint: SchemaFingerprint,
}

impl CompileOptions {
    #[must_use]
    pub fn new(
        compiler_version: CompilerVersion,
        asset_id: CompiledAssetId,
        source_map_id: SourceMapId,
        schema_fingerprint: SchemaFingerprint,
    ) -> Self {
        Self {
            compiler_version,
            asset_id,
            source_map_id,
            schema_fingerprint,
        }
    }

    /// Options for the asset `asset_id`: this compiler's version and `{asset_id}.map` as the
    /// source map, as every build host names them.
    ///
    /// # Errors
    /// Rejects an empty asset ID.
    pub fn for_asset(
        asset_id: impl Into<String>,
        schema_fingerprint: SchemaFingerprint,
    ) -> Result<Self, CompiledValueError> {
        let asset_id = CompiledAssetId::new(asset_id)?;
        let source_map_id = SourceMapId::new(format!("{}.map", asset_id.as_str()))?;
        Ok(Self::new(
            CompilerVersion::new(env!("CARGO_PKG_VERSION"))?,
            asset_id,
            source_map_id,
            schema_fingerprint,
        ))
    }
}

/// Result of compiling raw Recite inputs.
#[derive(Clone, Debug, PartialEq)]
pub struct CompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub asset: Option<CompiledAssetOutput>,
}

impl CompileReport {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.diagnostics.is_empty() && self.asset.is_some()
    }
}

/// Result of compiling only the runtime-facing canonical MessagePack bytes.
///
/// Content diagnostics prevent output, just as in [`CompileReport`]. This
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
        self.diagnostics.is_empty() && self.messagepack.is_some()
    }
}

/// Compiled model after complete source and optional schema validation.
///
/// No asset bytes, inspection JSON or canonical fingerprint are produced.
/// Encode the model with the core codec to validate its compiled payload and
/// produce canonical runtime bytes. Content diagnostics prevent output.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ModelCompileReport {
    pub diagnostics: Vec<Diagnostic>,
    pub dialogue: Option<CompiledDialogue>,
}

impl ModelCompileReport {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.diagnostics.is_empty() && self.dialogue.is_some()
    }
}

/// One compilation: its sources, asset header options and schema.
///
/// Every output runs the same complete source and schema validation, and content
/// diagnostics prevent output. Choose the output with [`asset`](Self::asset),
/// [`messagepack`](Self::messagepack), [`model`](Self::model) or
/// [`catalogued_model`](Self::catalogued_model). Sources are compiled in path order,
/// so outputs and diagnostics do not depend on input order.
#[derive(Clone, Debug)]
pub struct CompileRequest<'a> {
    sources: Sources<'a>,
    options: CompileOptions,
}

#[derive(Clone, Debug)]
enum Sources<'a> {
    Raw {
        inputs: Vec<CompileInput>,
        schema: Option<&'a ProjectSchema>,
    },
    /// The build request owns its fingerprints and schema.
    Captured(&'a BuildRequest),
}

impl<'a> CompileRequest<'a> {
    /// Compile raw sources, checking them against `schema` when one is supplied.
    #[must_use]
    pub fn new(
        inputs: impl IntoIterator<Item = CompileInput>,
        options: CompileOptions,
        schema: Option<&'a ProjectSchema>,
    ) -> Self {
        Self {
            sources: Sources::Raw {
                inputs: inputs.into_iter().collect(),
                schema,
            },
            options,
        }
    }

    /// Compile immutable captured build inputs without copying their source strings.
    ///
    /// The request's own schema input, if any, validates the sources, and the
    /// fingerprints it already holds are reused.
    #[must_use]
    pub fn from_build_request(request: &'a BuildRequest, options: CompileOptions) -> Self {
        Self {
            sources: Sources::Captured(request),
            options,
        }
    }

    /// Compile the runtime asset bytes, the model and deterministic inspection JSON.
    pub fn asset(self) -> Result<CompileReport, CompileError> {
        let report = self.compile(|dialogue, _, _| {
            let messagepack = serialize_messagepack(&dialogue)?;
            let inspection_json = serialize_inspection_json(&dialogue)?;
            Ok(CompiledAssetOutput {
                dialogue,
                messagepack,
                inspection_json,
            })
        })?;
        Ok(CompileReport {
            diagnostics: report.diagnostics,
            asset: report.output,
        })
    }

    /// Compile only the runtime-facing canonical MessagePack bytes.
    ///
    /// The bytes match [`asset`](Self::asset); the model and inspection JSON are not
    /// retained.
    pub fn messagepack(self) -> Result<MessagepackCompileReport, CompileError> {
        let report = self.compile(|dialogue, _, _| serialize_messagepack(&dialogue))?;
        Ok(MessagepackCompileReport {
            diagnostics: report.diagnostics,
            messagepack: report.output,
        })
    }

    /// Compile the model without encoding it.
    ///
    /// Canonical compiled-payload validation and fingerprinting remain the encoder's
    /// responsibility.
    pub fn model(self) -> Result<ModelCompileReport, CompileError> {
        let report = self.compile(|dialogue, _, _| Ok(dialogue))?;
        Ok(ModelCompileReport {
            diagnostics: report.diagnostics,
            dialogue: report.output,
        })
    }

    /// Compile the model and extract its POT without repeating lowering or validation.
    ///
    /// Translator context and model tables match separate [`model`](Self::model) and
    /// POT extraction. Encoding remains the caller's responsibility.
    pub fn catalogued_model(self) -> Result<CataloguedModelCompileReport, CompileError> {
        let report = self.compile(|dialogue, inputs, schema| {
            Ok(CataloguedModel {
                dialogue,
                catalogue: crate::pot::collect_pot(
                    inputs.iter().map(|input| &input.source_file),
                    schema,
                ),
            })
        })?;
        Ok(CataloguedModelCompileReport {
            diagnostics: report.diagnostics,
            output: report.output,
        })
    }

    fn compile<T>(
        self,
        emit: impl FnOnce(
            CompiledDialogue,
            &[LoweredInput],
            Option<&ProjectSchema>,
        ) -> Result<T, CompileError>,
    ) -> Result<PipelineReport<T>, CompileError> {
        match self.sources {
            Sources::Raw { inputs, schema } => compile_inputs_with_output(
                inputs.into_iter().map(Input::Raw),
                self.options,
                schema,
                |dialogue, lowered| emit(dialogue, lowered, schema),
            ),
            Sources::Captured(request) => {
                let schema = request
                    .inputs()
                    .iter()
                    .find_map(|input| input.schema_model());
                let inputs = request
                    .inputs()
                    .iter()
                    .filter(|input| input.kind() == &BuildInputKind::Source)
                    .map(Input::Captured);
                compile_inputs_with_output(inputs, self.options, schema, |dialogue, lowered| {
                    emit(dialogue, lowered, schema)
                })
            }
        }
    }
}

/// Runtime-facing compiled asset plus deterministic inspection output.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledAssetOutput {
    pub dialogue: CompiledDialogue,
    pub messagepack: Vec<u8>,
    pub inspection_json: String,
}

/// Compile raw Recite sources into a deterministic v0 compiled asset, without a schema.
///
/// Shorthand for `CompileRequest::new(inputs, options, None).asset()`; use
/// [`CompileRequest`] for a schema, another output or captured build inputs.
pub fn compile_inputs(
    inputs: impl IntoIterator<Item = CompileInput>,
    options: CompileOptions,
) -> Result<CompileReport, CompileError> {
    CompileRequest::new(inputs, options, None).asset()
}
