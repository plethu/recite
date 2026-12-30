use recite_compiler::{
    authoring::{
        AuthoringKernel, AuthoringRequest, BuildGeneration, BuildInput, BuildRequest,
        SavedDocument, SnapshotGeneration,
    },
    compile::{
        CompileInput, CompileOptions, CompileRequest, compile_inputs, validate_build_request,
    },
};
use recite_core::{
    Diagnostic, DiagnosticSeverity, DocumentKey, ScalarValue, Value,
    compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId},
};

const PATH: &str = "dialogue.recite";

fn options() -> Result<CompileOptions, Box<dyn std::error::Error>> {
    Ok(CompileOptions::new(
        CompilerVersion::new("visibility-test")?,
        CompiledAssetId::new("dialogue")?,
        SourceMapId::new("dialogue.map")?,
        SchemaFingerprint::NoSchema,
    ))
}

fn assert_blocking(diagnostics: &[Diagnostic], code: &str) {
    assert!(
        diagnostics.iter().any(|d| d.code.as_str() == code
            && d.severity == DiagnosticSeverity::Error
            && d.presentation.is_some()),
        "missing structured blocking {code} in {diagnostics:?}"
    );
}

#[test]
fn visibility_cannot_reach_raw_captured_or_preview_output() -> Result<(), Box<dyn std::error::Error>>
{
    for (body, recovered, local_refusal) in [
        (
            "? show_if=(connaît()) @c_go\n  Entrer.\n  -> END\n",
            false,
            true,
        ),
        (
            "> @l_prompt\n  こんにちは。\n  ? otherwise @c_go\n    行こう。\n    -> END\n",
            false,
            true,
        ),
        (
            "? show_if=(seen()) requires=(bad) @c_go\n  Go.\n  -> END\n",
            true,
            true,
        ),
        ("? show_if=(bad) @c_go\n  Go.\n  -> END\n", true, false),
    ] {
        let source = format!(":: start default\n{body}");
        let key = DocumentKey::new(PATH)?;
        let captured = BuildRequest::new(
            BuildGeneration::initial(),
            SnapshotGeneration::initial(),
            [BuildInput::saved_source(key.clone(), &source)],
        )?;
        let compiled = compile_inputs([CompileInput::new(PATH, &source)], options()?)?;
        let preview = CompileRequest::new([CompileInput::new(PATH, &source)], options()?, None)
            .catalogued_model()?;
        assert!(compiled.asset.is_none(), "{body}");
        assert!(preview.output.is_none(), "{body}");
        let blocking = if recovered {
            "RECITE_PARSE013"
        } else {
            "RECITE_VALIDATE063"
        };
        assert_blocking(&compiled.diagnostics, blocking);
        assert_eq!(validate_build_request(&captured), compiled.diagnostics);
        assert_eq!(preview.diagnostics, compiled.diagnostics);

        let mut kernel = AuthoringKernel::new();
        kernel.apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key, source)],
            [],
        ))?;
        let snapshot = kernel.snapshot();
        let document = &snapshot.documents()[0];
        assert_eq!(
            document.participation().ast_structure().is_complete(),
            !recovered
        );
        assert_blocking(document.diagnostics(), blocking);
        if local_refusal {
            assert_blocking(document.diagnostics(), "RECITE_VALIDATE063");
        }
    }
    Ok(())
}

#[test]
fn fallback_availability_is_rejected_at_each_authored_clause()
-> Result<(), Box<dyn std::error::Error>> {
    for (header, clauses) in [
        ("otherwise reason=hint", vec!["reason=hint"]),
        ("reason=hint otherwise", vec!["reason=hint"]),
        (
            "requires=(ready()) otherwise reason=hint",
            vec!["requires=(ready())", "reason=hint"],
        ),
        (
            "reason=hint otherwise requires=(ready())",
            vec!["reason=hint", "requires=(ready())"],
        ),
    ] {
        let source = format!(":: start default\n? {header} @c_go\n  Go.\n  -> END\n");
        let report = compile_inputs([CompileInput::new(PATH, &source)], options()?)?;
        assert!(report.asset.is_none());
        assert_blocking(&report.diagnostics, "RECITE_VALIDATE063");
        let mut offending = Vec::new();
        for diagnostic in &report.diagnostics {
            match diagnostic.code.as_str() {
                "RECITE_VALIDATE063" => {}
                "RECITE_VALIDATE064" => {
                    assert_eq!(diagnostic.severity, DiagnosticSeverity::Error);
                    assert_eq!(diagnostic.span.start.line(), 2);
                    let start = diagnostic.span.start.column() as usize - 3;
                    let end = diagnostic
                        .span
                        .end
                        .expect("clause span has an end")
                        .column() as usize
                        - 2;
                    offending.push(&header[start..end]);
                }
                _ => panic!("unexpected diagnostic: {diagnostic:?}"),
            }
        }
        assert_eq!(offending, clauses);
    }
    Ok(())
}

#[test]
fn visibility_like_metadata_still_compiles_unchanged() -> Result<(), Box<dyn std::error::Error>> {
    for (field, key, value) in [
        ("show_if=n", "show_if", ScalarValue::from("n").into()),
        ("show_if=true", "show_if", ScalarValue::from(true).into()),
        (
            r#"show_if="(call())""#,
            "show_if",
            ScalarValue::from("(call())").into(),
        ),
        (
            "show_if=[1,2]",
            "show_if",
            Value::Array(vec![ScalarValue::from(1_i64), ScalarValue::from(2_i64)]),
        ),
        ("otherwise=on", "otherwise", ScalarValue::from("on").into()),
        (
            r#"otherwise="text""#,
            "otherwise",
            ScalarValue::from("text").into(),
        ),
    ] {
        let source = format!(":: start default\n? {field} @c_go\n  Go.\n  -> END\n");
        let report = compile_inputs([CompileInput::new(PATH, &source)], options()?)?;
        assert_eq!(report.diagnostics, [], "{field}");
        let asset = report.asset.expect("metadata-only choice compiles");
        assert_eq!(asset.dialogue.choices[0].id.as_str(), "c_go");
        assert_eq!(asset.dialogue.choices[0].source_text, "Go.");

        let [entry] = asset.dialogue.metadata.as_slice() else {
            panic!("expected one metadata entry: {field}");
        };
        assert_eq!(entry.key, key);
        assert_eq!(entry.value, value);
    }
    Ok(())
}
