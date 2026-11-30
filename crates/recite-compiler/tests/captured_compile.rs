use recite_compiler::{
    authoring::{BuildGeneration, BuildInput, BuildRequest, SnapshotGeneration},
    compile::{CompileInput, CompileOptions, CompileRequest, validate_build_request},
};
use recite_core::{
    DocumentKey,
    compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId},
};

#[test]
fn immutable_captured_sources_match_raw_compilation_including_failures()
-> Result<(), Box<dyn std::error::Error>> {
    let authored = include_str!("../../../fixtures/recite/valid/core_language_spike.recite");
    for source in [
        authored.to_owned(),
        authored.replace('\n', "\r\n"),
        authored.replace('\n', "\r"),
        ":: start default\n:if broken(\n  malformed\n".into(),
        ":: start default\n-> missing.recite::nope\n".into(),
        ":: start default\n> @ffee6p8\n  世界, café.\n> @ffee6p8\n  Duplicate.\n-> END\n".into(),
    ] {
        let request = BuildRequest::new(
            BuildGeneration::initial(),
            SnapshotGeneration::initial(),
            [BuildInput::saved_source(
                DocumentKey::new("dialogue.recite")?,
                &source,
            )],
        )?;
        let options = CompileOptions::new(
            CompilerVersion::new("captured-test")?,
            CompiledAssetId::new("dialogue")?,
            SourceMapId::new("dialogue.map")?,
            SchemaFingerprint::NoSchema,
        );
        let raw = CompileRequest::new(
            [CompileInput::new("dialogue.recite", source)],
            options.clone(),
            None,
        );
        let captured = CompileRequest::from_build_request(&request, options);
        let expected = raw.clone().model()?;
        assert_eq!(captured.clone().model()?, expected);
        assert_eq!(captured.asset()?, raw.asset()?);
        assert_eq!(validate_build_request(&request), expected.diagnostics);
        assert_eq!(
            validate_build_request(&request.clone()),
            expected.diagnostics
        );
    }
    Ok(())
}
