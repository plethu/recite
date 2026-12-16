use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    ScalarValue,
    ast::InterpolationType,
    compiled::{
        CompiledAssetId, CompiledDialogue, CompiledInterpolationBinding, CompilerVersion,
        SourceMapId,
    },
    schema::{ProjectSchema, load_schema_manifest_str},
};
use recite_runtime::{
    DialogueEvent, EmptyDialogueContext, LocaleResolution, localisation::InterpolationValues,
    next_with, start_scene,
};

fn schema() -> ProjectSchema {
    load_schema_manifest_str(
        "schema/inputs.schema.json",
        r#"{"schema_version": 1, "inputs": {
            "name": {"type": "string"},
            "remaining": {"type": "int"},
            "gold": {"type": "int"}
        }}"#,
    )
    .schema
    .expect("valid schema")
}

fn compile(source: &str, schema: &ProjectSchema) -> CompiledDialogue {
    let report = CompileRequest::new(
        [CompileInput::new("dialogue/inputs.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.0.1").expect("compiler version"),
            CompiledAssetId::new("inputs").expect("asset id"),
            SourceMapId::new("inputs-map").expect("source map id"),
            schema.canonical_fingerprint(),
        ),
        Some(schema),
    )
    .asset()
    .expect("compiles");
    assert_eq!(report.diagnostics, []);
    report.asset.expect("asset").dialogue
}

fn binding(name: &str, value: &str, value_type: InterpolationType) -> CompiledInterpolationBinding {
    CompiledInterpolationBinding {
        name: name.to_owned(),
        value: value.to_owned(),
        value_type,
    }
}

fn render(asset: &CompiledDialogue, remaining: i64) -> String {
    let mut session = start_scene(asset, None).expect("starts");
    let mut values = InterpolationValues::new();
    values.insert("name".to_owned(), ScalarValue::from("Ada"));
    values.insert("remaining".to_owned(), ScalarValue::from(remaining));
    let DialogueEvent::Line(line) = next_with(
        asset,
        &mut session,
        &EmptyDialogueContext,
        LocaleResolution::new().with_values(&values),
    )
    .expect("renders") else {
        panic!("expected a line");
    };
    line.text
}

#[test]
fn a_plural_line_reads_inputs_and_picks_its_form_by_the_plural_input() {
    let schema = schema();
    let asset = compile(
        concat!(
            ":: start default\n",
            "> plural=remaining @ycxgk0k\n",
            "  {name} has one letter.\n",
            "  | {name} has {remaining} letters.\n",
            "-> END\n",
        ),
        &schema,
    );
    assert_eq!(
        asset.lines[0].interpolation_bindings,
        [
            binding("name", "name", InterpolationType::String),
            binding("remaining", "remaining", InterpolationType::Integer),
            binding("count", "remaining", InterpolationType::Integer),
        ]
    );
    assert_eq!(render(&asset, 1), "Ada has one letter.");
    assert_eq!(render(&asset, 3), "Ada has 3 letters.");
}

#[test]
fn an_input_compiles_to_the_row_its_bind_field_would() {
    let schema = schema();
    let line = |header: &str| {
        let source = format!(":: start default\n> {header}@ycxgk0k\n  {{gold}} gold.\n-> END\n");
        compile(&source, &schema).lines[0]
            .interpolation_bindings
            .clone()
    };
    assert_eq!(line(""), line("bind=(gold:int=$gold) "));
}

#[test]
fn a_shown_value_prints_whatever_the_game_gives_but_a_plural_count_must_be_whole() {
    let schema = schema();
    let asset = compile(
        concat!(
            ":: start default\n",
            "> plural=remaining @ycxgk0k\n",
            "  {name} has one letter.\n",
            "  | {name} has {remaining} letters.\n",
            "-> END\n",
        ),
        &schema,
    );
    let next = |name: ScalarValue, remaining: ScalarValue| {
        let mut session = start_scene(&asset, None).expect("starts");
        let mut values = InterpolationValues::new();
        values.insert("name".to_owned(), name);
        values.insert("remaining".to_owned(), remaining);
        next_with(
            &asset,
            &mut session,
            &EmptyDialogueContext,
            LocaleResolution::new().with_values(&values),
        )
        .map(|event| match event {
            DialogueEvent::Line(line) => line.text,
            other => panic!("expected a line, got {other:?}"),
        })
    };

    assert_eq!(
        next(ScalarValue::from(7_i64), ScalarValue::from(2_i64)),
        Ok("7 has 2 letters.".to_owned())
    );
    assert_eq!(
        next(ScalarValue::from(true), ScalarValue::from(2_i64)),
        Ok("true has 2 letters.".to_owned())
    );
    assert_eq!(
        next(ScalarValue::from("Ada"), ScalarValue::from("two")),
        Err(recite_runtime::DialogueError::InvalidPluralCount {
            name: "remaining".to_owned(),
            reason: "expected int, got string".to_owned(),
        })
    );
}
