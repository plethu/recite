use super::*;

/// The parser never lowers a multi-line plural form, but the AST is public.
#[test]
fn plural_lines_reject_multi_line_forms() {
    let source = concat!(
        ":: start default\n",
        "> bind=(count:int=$remaining) @rthh7ab\n",
        "  You have one letter.\n",
        "  | You have {count} letters.\n",
        "-> END\n",
    );
    let mut source_file = lower("dialogue/plural.recite", source);
    let Statement::Line(line) = &mut source_file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    line.source_text.text.push_str("\nA third source form.");
    let report = validate_source_files(&[source_file]);
    assert_codes(&report, ["RECITE_VALIDATE046"]);
}

#[test]
fn count_binding_without_a_continuation_is_ordinary_interpolation() {
    let source = concat!(
        ":: start default\n",
        "> bind=(count:int=$remaining) @rthh7ab\n",
        "  You have {count} letters.\n",
        "-> END\n",
    );
    let source_file = lower("dialogue/interpolation-count.recite", source);
    let report = validate_source_files(&[source_file]);
    assert_codes(&report, []);
}

#[test]
fn plural_forms_may_use_distinct_non_count_bindings() {
    let source = concat!(
        ":: start default\n",
        "> bind=(count:int=$remaining) bind=(name:string=$name) @rthh7ab\n",
        "  {name} has one letter.\n",
        "  | You have {count} letters.\n",
        "-> END\n",
    );
    let source_file = lower("dialogue/plural.recite", source);
    let report = validate_source_files(&[source_file]);
    assert!(report.is_ok(), "plural forms should validate: {report:?}");
}

#[test]
fn unsupported_interpolation_type_aliases_are_rejected_before_compilation() {
    for value_type in ["integer", "boolean"] {
        let source = format!(
            ":: start default\n> bind=(name:{value_type}=$display) @ycxgk0k\n  Hello, {{name}}.\n-> END\n"
        );
        let report = recite_compiler::compile::compile_inputs(
            [recite_compiler::compile::CompileInput::new(
                "dialogue/interpolation.recite",
                source,
            )],
            recite_compiler::compile::CompileOptions::new(
                recite_core::compiled::CompilerVersion::new("0.0.1")
                    .expect("valid compiler version"),
                recite_core::compiled::CompiledAssetId::new("interpolation")
                    .expect("valid asset id"),
                recite_core::compiled::SourceMapId::new("interpolation-map")
                    .expect("valid source map id"),
                recite_core::compiled::SchemaFingerprint::NoSchema,
            ),
        )
        .expect("compilation reports source diagnostics");

        assert!(report.asset.is_none(), "{value_type}");
        assert_eq!(report.diagnostics.len(), 1, "{value_type}");
        let diagnostic = &report.diagnostics[0];
        assert_eq!(diagnostic.code.as_str(), "RECITE_PARSE008");
        assert_eq!(diagnostic.span.start.line(), 2);
        assert_eq!(diagnostic.span.start.column(), 14);
        assert_eq!(
            diagnostic.span.end.map(|position| position.column()),
            Some(13 + u32::try_from(value_type.chars().count()).expect("in range"))
        );
    }
}
