use recite_compiler::{
    bench_support,
    compile::{CompileInput, CompileOptions, CompileRequest, CompiledAssetOutput},
    pot::extract_pot_with_schema,
    validation::{ValidationReport, validate_inputs, validate_source_files},
};
use recite_core::{
    ast::SourceFile,
    compiled::{CompiledAssetId, CompilerVersion, SourceMapId},
    po::PotDocument,
    schema::{ProjectSchema, load_schema_manifest_str},
};
use recite_parser::{Parse, parse};

use crate::project::BenchmarkProject;
use crate::{BenchmarkResult, error};

#[derive(Clone, Debug)]
pub struct CompilerProject {
    inputs: Vec<CompileInput>,
    source_files: Vec<SourceFile>,
    schema: ProjectSchema,
    options: CompileOptions,
}

impl CompilerProject {
    pub fn load(project: &BenchmarkProject) -> BenchmarkResult<Self> {
        let inputs = project
            .source_files()?
            .into_iter()
            .map(|file| CompileInput::new(file.path, file.source))
            .collect::<Vec<_>>();
        let source_files = lower_sources(&inputs)?;
        let schema_file = project.schema_file()?;
        let schema_report = load_schema_manifest_str(schema_file.path, &schema_file.source);
        if !schema_report.diagnostics.is_empty() {
            return Err(error(format!(
                "schema fixture has {} diagnostics",
                schema_report.diagnostics.len()
            )));
        }
        let Some(schema) = schema_report.schema else {
            return Err(error("schema fixture did not produce a schema"));
        };
        let options = CompileOptions::new(
            CompilerVersion::new("benchmarks")?,
            CompiledAssetId::new(format!("benchmark-{}", project.fixture().asset_stem()))?,
            SourceMapId::new(format!(
                "benchmark-{}-source-map",
                project.fixture().asset_stem()
            ))?,
            schema.canonical_fingerprint(),
        );
        Ok(Self {
            inputs,
            source_files,
            schema,
            options,
        })
    }

    #[must_use]
    pub fn compile_inputs(&self) -> Vec<CompileInput> {
        self.inputs.clone()
    }

    #[must_use]
    pub fn source_files(&self) -> Vec<SourceFile> {
        self.source_files.clone()
    }

    #[must_use]
    pub fn schema(&self) -> &ProjectSchema {
        &self.schema
    }

    #[must_use]
    pub fn options(&self) -> CompileOptions {
        self.options.clone()
    }

    pub fn compile_with_schema(&self) -> BenchmarkResult<CompiledProject> {
        let report =
            CompileRequest::new(self.compile_inputs(), self.options(), Some(self.schema()))
                .asset()?;
        if !report.is_ok() {
            return Err(error(format!(
                "compile fixture produced {} diagnostics; first: {}",
                report.diagnostics.len(),
                report
                    .diagnostics
                    .first()
                    .map_or("none", |diagnostic| diagnostic.message.as_str())
            )));
        }
        let Some(asset) = report.asset else {
            return Err(error("compile fixture did not produce an asset"));
        };
        Ok(CompiledProject { asset })
    }
}

#[derive(Clone, Debug)]
pub struct CompiledProject {
    asset: CompiledAssetOutput,
}

impl CompiledProject {
    #[must_use]
    pub fn asset(&self) -> &CompiledAssetOutput {
        &self.asset
    }
}

pub fn parse_inputs(inputs: &[CompileInput]) -> BenchmarkResult<Vec<Parse>> {
    let parses = inputs
        .iter()
        .map(|input| parse(&input.path, &input.source))
        .collect::<Vec<_>>();
    let diagnostics = parses
        .iter()
        .map(|parse| parse.diagnostics().len())
        .sum::<usize>();
    if diagnostics != 0 {
        return Err(error(format!(
            "source fixtures produced {diagnostics} parse diagnostics"
        )));
    }
    Ok(parses)
}

pub fn lower_inputs(inputs: &[CompileInput]) -> BenchmarkResult<Vec<SourceFile>> {
    lower_sources(inputs)
}

pub fn validate_without_schema(source_files: &[SourceFile]) -> ValidationReport {
    validate_source_files(source_files)
}

pub fn validate_with_schema(
    source_files: &[SourceFile],
    schema: &ProjectSchema,
) -> ValidationReport {
    validate_inputs(
        source_files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    )
}

pub fn resolve_block_references(source_files: &[SourceFile]) -> bench_support::CompilerPhaseProbe {
    bench_support::resolve_block_references(source_files)
}

pub fn validate_localisable_id_uniqueness(
    source_files: &[SourceFile],
) -> bench_support::CompilerPhaseProbe {
    bench_support::validate_localisable_id_uniqueness(source_files)
}

pub fn validate_markup(
    source_files: &[SourceFile],
    schema: &ProjectSchema,
) -> bench_support::CompilerPhaseProbe {
    bench_support::validate_markup(source_files, schema)
}

pub fn compile_with_schema(project: &CompilerProject) -> BenchmarkResult<CompiledProject> {
    project.compile_with_schema()
}

pub fn extract_pot(project: &CompilerProject) -> BenchmarkResult<PotDocument> {
    let report = extract_pot_with_schema(project.compile_inputs(), project.schema());
    if !report.is_ok() {
        return Err(error(format!(
            "POT extraction fixture produced {} diagnostics",
            report.diagnostics.len()
        )));
    }
    report
        .catalog
        .ok_or_else(|| error("POT extraction did not produce a catalog"))
}

pub fn serialize_compiled_asset(project: &CompiledProject) -> BenchmarkResult<Vec<u8>> {
    bench_support::serialize_compiled_asset(&project.asset.dialogue).map_err(Into::into)
}

pub fn serialize_inspection_json(project: &CompiledProject) -> BenchmarkResult<String> {
    bench_support::serialize_inspection_json(&project.asset.dialogue).map_err(Into::into)
}

fn lower_sources(inputs: &[CompileInput]) -> BenchmarkResult<Vec<SourceFile>> {
    let mut source_files = Vec::with_capacity(inputs.len());
    for input in inputs {
        let parse = parse(&input.path, &input.source);
        let lowered = parse.lower_source_file();
        if let Some(diagnostic) = lowered.diagnostics.first() {
            return Err(error(format!(
                "source fixture `{}` produced {} parse diagnostics; line {}: {}",
                input.path,
                lowered.diagnostics.len(),
                diagnostic.span.start.line(),
                diagnostic.message
            )));
        }
        source_files.push(lowered.source_file);
    }
    Ok(source_files)
}
