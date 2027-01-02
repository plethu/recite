use recite_adapter::LoadedDialogue;
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    encode_compiled_dialogue,
};

pub(super) fn asset(source: &str) -> Result<LoadedDialogue, Box<dyn std::error::Error>> {
    Ok(LoadedDialogue::from_vec(encode_compiled_dialogue(
        &compiled(source)?,
    )?)?)
}

pub(super) fn compiled(source: &str) -> Result<CompiledDialogue, Box<dyn std::error::Error>> {
    let report = compile_inputs(
        [CompileInput::new("test.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.0.1")?,
            CompiledAssetId::new("test.recitec")?,
            SourceMapId::new("test.recitec.map")?,
            SchemaFingerprint::NoSchema,
        ),
    )?;
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let compiled = report
        .asset
        .ok_or_else(|| std::io::Error::other("compiler emitted no asset"))?;
    Ok(compiled.dialogue)
}
