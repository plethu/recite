#![cfg(test)]

use recite_compiler::compile::{
    CompileError, CompileInput, CompileOptions, CompileRequest, compile_inputs,
};
use recite_core::{
    compiled::{
        CompiledAssetId, CompilerVersion, FlatDialogue, SchemaFingerprint, SourceMapId,
        encode_compiled_dialogue,
    },
    schema::{
        ProjectSchema, ProjectionQueryFunctionDefinition, SchemaTypeRef, load_schema_manifest_str,
    },
};

fn options(schema: Option<&ProjectSchema>) -> CompileOptions {
    CompileOptions::new(
        CompilerVersion::new("asset-bytes-test").expect("valid compiler version"),
        CompiledAssetId::new("dialogue.recitec").expect("valid asset ID"),
        SourceMapId::new("dialogue.recitec.map").expect("valid source map ID"),
        schema.map_or(
            SchemaFingerprint::NoSchema,
            ProjectSchema::canonical_fingerprint,
        ),
    )
}

#[test]
fn asset_bytes_only_matches_full_output_for_unicode_forms_and_project_order() {
    for source in [
        include_str!("../../../fixtures/recite/valid/core_language_spike.recite"),
        include_str!("../../../fixtures/recite/valid/language_pressure.recite"),
    ] {
        let inputs = [CompileInput::new("dialogue.recite", source)];
        let full = compile_inputs(inputs.clone(), options(None)).unwrap();
        let model = CompileRequest::new(inputs.clone(), options(None), None)
            .model()
            .unwrap();
        assert!(model.is_ok(), "{:?}", model.diagnostics);
        let payload = CompileRequest::new(inputs, options(None), None)
            .asset_bytes()
            .unwrap();
        assert!(full.is_ok(), "{:?}", full.diagnostics);
        assert!(payload.is_ok(), "{:?}", payload.diagnostics);
        let asset = full.asset.unwrap();
        assert_eq!(model.dialogue.as_ref(), Some(&asset.dialogue));
        assert_eq!(
            encode_compiled_dialogue(&model.dialogue.unwrap()).unwrap(),
            asset.bytes
        );
        let bytes = payload.bytes.unwrap();
        assert_eq!(bytes, asset.bytes);
        assert_eq!(
            FlatDialogue::read(&bytes)
                .and_then(|asset| asset.materialize_dialogue())
                .unwrap(),
            asset.dialogue
        );
        assert_ne!(asset.inspection_json, "");
    }

    let inputs = [
        CompileInput::new(
            "z.recite",
            ":: start default\n> @ffee6p8\n  Hello.\n-> a.recite::other\n",
        ),
        CompileInput::new("a.recite", ":: other\n> @rthh7ab\n  Goodbye.\n-> END\n"),
    ];
    let full = compile_inputs(inputs.clone(), options(None))
        .unwrap()
        .asset
        .unwrap();
    let forward = CompileRequest::new(inputs.clone(), options(None), None)
        .asset_bytes()
        .unwrap()
        .bytes
        .unwrap();
    let reverse = CompileRequest::new(inputs.clone().into_iter().rev(), options(None), None)
        .asset_bytes()
        .unwrap()
        .bytes
        .unwrap();
    assert_eq!(forward, full.bytes);
    assert_eq!(forward, reverse);
    let model = CompileRequest::new(inputs.into_iter().rev(), options(None), None)
        .model()
        .unwrap()
        .dialogue
        .unwrap();
    assert_eq!(encode_compiled_dialogue(&model).unwrap(), forward);
}

#[test]
fn asset_bytes_only_with_schema_preserves_reasons_and_canonical_schema_identity() {
    let schema = load_schema_manifest_str(
        "generated.json",
        include_str!("../../../fixtures/schema/valid/generated_manifest.json"),
    )
    .schema
    .unwrap();
    let inputs = [CompileInput::new(
        "dialogue.recite",
        concat!(
            ":: start default\n",
            "? requires=(trust_gte(hazel, rhea, 3)) reason=innkeeper_trust_hint @z58rq7p\n",
            "  What's the news?\n  -> END\n",
        ),
    )];
    let full = CompileRequest::new(inputs.clone(), options(Some(&schema)), Some(&schema))
        .asset()
        .unwrap();
    let model = CompileRequest::new(inputs.clone(), options(Some(&schema)), Some(&schema))
        .model()
        .unwrap();
    let payload = CompileRequest::new(inputs, options(Some(&schema)), Some(&schema))
        .asset_bytes()
        .unwrap();
    assert!(full.is_ok(), "{:?}", full.diagnostics);
    assert!(payload.is_ok(), "{:?}", payload.diagnostics);
    let bytes = payload.bytes.unwrap();
    let asset = full.asset.unwrap();
    assert_eq!(model.dialogue, Some(asset.dialogue.clone()));
    assert_eq!(bytes, asset.bytes);
    let decoded = FlatDialogue::read(&bytes)
        .and_then(|asset| asset.materialize_dialogue())
        .unwrap();
    assert_eq!(decoded, asset.dialogue);
    assert_eq!(
        decoded.header.schema_fingerprint,
        schema.canonical_fingerprint()
    );
    assert_ne!(decoded.availability_reasons, []);
}

#[test]
fn asset_bytes_only_preserves_parse_and_validation_diagnostics_without_output() {
    for inputs in [
        vec![
            CompileInput::new("z.recite", ":: start default\n:if (\n"),
            CompileInput::new("a.recite", ":: other\n:if (\n"),
        ],
        vec![CompileInput::new(
            "reference.recite",
            ":: start default\n-> missing\n",
        )],
        vec![CompileInput::new(
            "duplicate.recite",
            concat!(
                ":: start default\n> @ffee6p8\n  First.\n",
                "> @ffee6p8\n  Second.\n-> END\n",
            ),
        )],
    ] {
        let full = compile_inputs(inputs.clone(), options(None)).unwrap();
        let model = CompileRequest::new(inputs.clone(), options(None), None)
            .model()
            .unwrap();
        let payload = CompileRequest::new(inputs, options(None), None)
            .asset_bytes()
            .unwrap();
        assert_ne!(full.diagnostics, []);
        assert_eq!(payload.diagnostics, full.diagnostics);
        assert_eq!(model.diagnostics, full.diagnostics);
        assert!(!model.is_ok());
        assert!(model.dialogue.is_none());
        assert!(!payload.is_ok());
        assert!(payload.bytes.is_none());
        assert!(full.asset.is_none());
    }
}

#[test]
fn asset_bytes_only_checks_schema_uses_and_unused_invalid_declarations() {
    let mut invalid = ProjectSchema::empty_v1();
    invalid.projection_queries.insert("unused_lookup".into(), {
        let mut function =
            ProjectionQueryFunctionDefinition::new(SchemaTypeRef::Enum("missing_enum".into()));
        function.max_calls_per_event = Some(1);
        function
    });
    for (schema, source) in [
        (invalid, ":: start default\n> @ffee6p8\n  Hello.\n-> END\n"),
        (
            ProjectSchema::empty_v1(),
            ":: start default\n! immediate missing_effect(snap)\n",
        ),
    ] {
        let inputs = [CompileInput::new("dialogue.recite", source)];
        let full = CompileRequest::new(inputs.clone(), options(Some(&schema)), Some(&schema))
            .asset()
            .unwrap();
        let model = CompileRequest::new(inputs.clone(), options(Some(&schema)), Some(&schema))
            .model()
            .unwrap();
        let payload = CompileRequest::new(inputs, options(Some(&schema)), Some(&schema))
            .asset_bytes()
            .unwrap();
        assert_ne!(full.diagnostics, []);
        assert_eq!(payload.diagnostics, full.diagnostics);
        assert_eq!(model.diagnostics, full.diagnostics);
        assert!(!model.is_ok());
        assert!(model.dialogue.is_none());
        assert!(!payload.is_ok());
        assert!(payload.bytes.is_none());
        assert!(full.asset.is_none());
    }
}

#[test]
fn asset_bytes_only_preserves_non_content_failures() {
    let full = compile_inputs([], options(None)).unwrap_err();
    let payload = CompileRequest::new([], options(None), None)
        .asset_bytes()
        .unwrap_err();
    let model = CompileRequest::new([], options(None), None)
        .model()
        .unwrap_err();
    assert!(matches!(full, CompileError::InvalidValidatedInput(_)));
    assert_eq!(
        std::mem::discriminant(&payload),
        std::mem::discriminant(&full)
    );
    assert_eq!(payload.to_string(), full.to_string());
    assert_eq!(model.to_string(), full.to_string());
}
