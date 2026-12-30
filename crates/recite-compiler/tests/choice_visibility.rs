use recite_compiler::{
    authoring::{
        AuthoringKernel, AuthoringRequest, BuildGeneration, BuildInput, BuildRequest,
        FunctionReferenceKind, SavedDocument, SnapshotGeneration,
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
            "? show_if=(connaît()) @c_go\n  Entrer.\n  -> END\n# note\n? otherwise @c_else\n  Plus tard.\n  -> END\n",
            false,
            true,
        ),
        (
            "> @l_prompt\n  こんにちは。\n  ? otherwise @c_go\n    行こう。\n    -> END\n  ? show_if=(seen()) @c_seen\n    戻る。\n    -> END\n",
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
        assert_eq!(group_diagnostics(&source, &compiled.diagnostics), []);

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
        let source = format!(
            ":: start default\n? {header} @c_go\n  Go.\n  -> END\n? show_if=(ready()) @c_wait\n  Wait.\n  -> END\n"
        );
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

fn group_diagnostics<'a>(
    source: &'a str,
    diagnostics: &'a [Diagnostic],
) -> Vec<(&'a str, u32, &'a str)> {
    diagnostics
        .iter()
        .filter_map(|d| {
            let code = d.code.as_str();
            if !matches!(
                code,
                "RECITE_VALIDATE065"
                    | "RECITE_VALIDATE066"
                    | "RECITE_VALIDATE067"
                    | "RECITE_VALIDATE068"
            ) {
                return None;
            }
            let line = d.span.start.line();
            let end = d.span.end.expect("choice clause has an end");
            assert_eq!(end.line(), line);
            let header = source.lines().nth(line as usize - 1).expect("header line");
            let clause = &header[d.span.start.column() as usize - 1..end.column() as usize];
            Some((code, line, clause))
        })
        .collect()
}

fn choice(indent: &str, header: &str) -> String {
    format!("{indent}? {header}\n{indent}  Go.\n{indent}  -> END\n")
}

fn check_group_paths(
    source: &str,
    expected: &[(&str, u32, &str)],
) -> Result<Vec<Diagnostic>, Box<dyn std::error::Error>> {
    let raw = compile_inputs([CompileInput::new(PATH, source)], options()?)?;
    let preview = CompileRequest::new([CompileInput::new(PATH, source)], options()?, None)
        .catalogued_model()?;
    let key = DocumentKey::new(PATH)?;
    let captured = BuildRequest::new(
        BuildGeneration::initial(),
        SnapshotGeneration::initial(),
        [BuildInput::saved_source(key.clone(), source)],
    )?;
    let mut kernel = AuthoringKernel::new();
    kernel.apply(AuthoringRequest::new(
        SnapshotGeneration::initial(),
        [SavedDocument::new(key, source)],
        [],
    ))?;
    assert!(raw.asset.is_none(), "{source}");
    assert!(preview.output.is_none(), "{source}");
    assert_eq!(validate_build_request(&captured), raw.diagnostics);
    assert_eq!(preview.diagnostics, raw.diagnostics);
    assert_eq!(
        group_diagnostics(source, &raw.diagnostics),
        expected,
        "{source}"
    );
    assert_eq!(
        group_diagnostics(source, kernel.snapshot().documents()[0].diagnostics()),
        expected,
        "{source}"
    );
    for (code, ..) in expected {
        assert_blocking(&raw.diagnostics, code);
    }
    Ok(raw.diagnostics)
}

#[test]
fn prompt_group_rules_apply_to_standalone_and_attached_choices()
-> Result<(), Box<dyn std::error::Error>> {
    for (prefix, indent, first_line) in [
        (":: start default\n", "", 2),
        (":: start default\n> @l_prompt\n  Prompt.\n", "  ", 4),
    ] {
        let guard = choice(indent, "show_if=(ready()) @c_a");
        let other_guard = choice(indent, "show_if=(seen()) @c_b");
        let fallback = choice(indent, "otherwise @c_c");
        let duplicate = choice(indent, "otherwise @c_d");
        let third_fallback = choice(indent, "otherwise @c_e");
        let locked = choice(indent, "requires=(ready()) @c_lock");
        for body in [
            format!("{fallback}{guard}{other_guard}"),
            format!("{guard}{fallback}{other_guard}"),
            format!("{guard}{other_guard}{fallback}"),
            format!("{guard}{locked}"),
        ] {
            let diagnostics = check_group_paths(&format!("{prefix}{body}"), &[])?;
            assert!(
                diagnostics
                    .iter()
                    .all(|d| d.code.as_str() == "RECITE_VALIDATE063")
            );
        }
        check_group_paths(
            &format!("{prefix}{guard}{other_guard}"),
            &[("RECITE_VALIDATE068", first_line, "show_if=(ready())")],
        )?;
        check_group_paths(
            &format!("{prefix}{fallback}{duplicate}{third_fallback}"),
            &[
                ("RECITE_VALIDATE065", first_line, "otherwise"),
                ("RECITE_VALIDATE067", first_line + 3, "otherwise"),
                ("RECITE_VALIDATE067", first_line + 6, "otherwise"),
            ],
        )?;
        check_group_paths(
            &format!("{prefix}{fallback}{locked}{duplicate}"),
            &[
                ("RECITE_VALIDATE066", first_line, "otherwise"),
                ("RECITE_VALIDATE067", first_line + 6, "otherwise"),
            ],
        )?;
    }
    Ok(())
}

#[test]
fn prompt_boundaries_follow_statement_lists() -> Result<(), Box<dyn std::error::Error>> {
    let guard = "show_if=(ready()) @c_a";
    let fallback = "otherwise @c_b";
    let expected = |at, orphan| {
        [
            ("RECITE_VALIDATE068", at, "show_if=(ready())"),
            ("RECITE_VALIDATE065", orphan, "otherwise"),
        ]
    };
    let top = ":: start default\n";
    for separator in ["> @l_separate\n  Separate.\n", ":: other\n"] {
        let source = format!(
            "{top}{}{separator}{}",
            choice("", guard),
            choice("", fallback)
        );
        check_group_paths(
            &source,
            &expected(2, 5 + u32::try_from(separator.lines().count())?),
        )?;
    }
    check_group_paths(
        &format!(
            "{top}:if ready()\n{}:else\n{}",
            choice("  ", guard),
            choice("  ", fallback)
        ),
        &expected(3, 7),
    )?;
    check_group_paths(
        &format!(
            "{top}:match phase()\n  :case early\n{}  :case _\n{}",
            choice("    ", guard),
            choice("    ", fallback)
        ),
        &expected(4, 8),
    )?;
    check_group_paths(
        &format!(
            "{top}{}:if ready()\n{}",
            choice("", guard),
            choice("  ", fallback)
        ),
        &expected(2, 6),
    )?;
    let diagnostics = check_group_paths(
        &format!(
            "{top}> @l_prompt\n  Prompt.\n{}  -> END\n{}",
            choice("  ", guard),
            choice("  ", fallback),
        ),
        &[],
    )?;
    assert_blocking(&diagnostics, "RECITE_VALIDATE013");
    Ok(())
}

#[test]
fn recovered_headers_do_not_add_prompt_errors() -> Result<(), Box<dyn std::error::Error>> {
    for (header, metadata_only) in [
        ("show_if=(ready()) show_if=(seen())", true),
        ("show_if=(ready()) otherwise", true),
        ("otherwise show_if=(ready())", true),
        ("otherwise otherwise", true),
        ("show_if=(broken)", false),
    ] {
        let mut source = format!(
            ":: start default\n{}",
            choice("", &format!("{header} @c_a"))
        );
        if !metadata_only {
            source += &choice("", "show_if=(ready()) @c_b");
        }
        let diagnostics = check_group_paths(&source, &[])?;
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code.as_str().starts_with("RECITE_PARSE"))
        );
        let mut kernel = AuthoringKernel::new();
        kernel.apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(DocumentKey::new(PATH)?, source)],
            [],
        ))?;
        let participation = kernel.snapshot().documents()[0].participation();
        assert!(!participation.metadata().is_complete(), "{header}");
        assert_eq!(
            participation.condition_functions().is_complete(),
            metadata_only
        );
        assert_eq!(participation.ast_structure().is_complete(), metadata_only);
    }
    Ok(())
}

#[test]
fn authoring_refreshes_and_relocates_guard_references_and_diagnostics()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = recite_core::schema::load_schema_manifest_str(
        "dialogue.schema.json",
        r#"{
            "schema_version": 1,
            "types": {"phase": {"kind": "enum", "values": ["early"]}},
            "conditions": {
                "phase": {"params": [], "returns": "enum:phase"},
                "seen": {"params": [{"name": "count", "type": "int"}]},
                "ready": {"params": []}
            }
        }"#,
    )
    .schema
    .expect("valid schema");
    let mut kernel = AuthoringKernel::with_schema(schema)?;
    let key = DocumentKey::new(PATH)?;
    let block = ":: start default\n";
    let original = choice("", "show_if=(phase()) requires=(ready()) @c_a");
    let edited = choice("", "show_if=(seen(wrong=1)) requires=(ready()) @c_a");
    let fallback = choice("", "otherwise @c_b");
    for (source, guard_name, guard_line, code, missing_fallback) in [
        (
            format!("{block}{original}"),
            "phase",
            2,
            "RECITE_VALIDATE038",
            true,
        ),
        (
            format!("{block}{edited}{fallback}"),
            "seen",
            2,
            "RECITE_VALIDATE056",
            false,
        ),
        (
            format!("\n{block}{edited}{fallback}"),
            "seen",
            3,
            "RECITE_VALIDATE056",
            false,
        ),
    ] {
        kernel.apply(AuthoringRequest::new(
            kernel.snapshot().generation(),
            [SavedDocument::new(key.clone(), &source)],
            [],
        ))?;
        let snapshot = kernel.snapshot();
        let document = &snapshot.documents()[0];
        let references = document.summary().condition_functions();
        assert_eq!(references.len(), 2);
        for (reference, name) in references.iter().zip([guard_name, "ready"]) {
            assert_eq!(reference.name(), name);
            assert_eq!(reference.kind(), FunctionReferenceKind::BooleanCondition);
            assert_eq!(reference.span().start.line(), guard_line);
        }
        assert_blocking(document.diagnostics(), code);
        assert!(
            document
                .diagnostics()
                .iter()
                .any(|d| { d.code.as_str() == code && d.span.start.line() == guard_line })
        );
        assert_eq!(
            group_diagnostics(&source, document.diagnostics())
                .iter()
                .map(|(code, ..)| *code)
                .collect::<Vec<_>>(),
            if missing_fallback {
                vec!["RECITE_VALIDATE068"]
            } else {
                Vec::new()
            },
        );
    }
    Ok(())
}

#[test]
fn a_guard_requires_a_schema_for_named_arguments() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        ":: start default\n{}{}",
        choice("", "show_if=(seen(count=1)) requires=(ready()) @c_a"),
        choice("", "otherwise @c_b"),
    );
    let diagnostics = check_group_paths(&source, &[])?;
    assert_blocking(&diagnostics, "RECITE_VALIDATE059");
    Ok(())
}
