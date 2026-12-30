//! Every source, schema and catalogue rule validation must reject, with the
//! diagnostic that rejects it. Each case is the generated-program schema and
//! a minimal source that breaks exactly one rule.

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    compiled::{CompiledAssetId, CompilerVersion, SourceMapId},
    schema::load_schema_manifest_str,
};
use recite_testkit::{SCHEMA_JSON, SCHEMA_PATH};

/// The generated schema, extended with what the rules below need: two
/// markup tags (`slow` nests, `shake` does not), availability reasons with
/// and without a parameter, an `item` registry used by a condition and
/// an effect, and a string and a second int input.
fn spec_schema() -> String {
    SCHEMA_JSON.replacen(
        "\"schema_version\": 1,",
        concat!(
            "\"schema_version\": 1,\n",
            "  \"markup\": {",
            "\"slow\": {\"requires_closing\": true, \"translatable\": true}, ",
            "\"shake\": {\"requires_closing\": true, \"translatable\": true, \"allows_nesting\": false}",
            "},\n",
            "  \"availability_reasons\": {",
            "\"not_yet\": {\"template\": \"Not yet.\"}, ",
            "\"needs\": {\"template\": \"Needs {who}.\", \"params\": [{\"name\": \"who\", \"type\": \"enum:actor\"}]}",
            "},\n",
            "  \"registries\": {\"item\": {\"values\": [\"brass_key\"]}},",
        ),
        1,
    )
    .replacen(
        "\"inputs\": {\"count\": {\"type\": \"int\"}},",
        "\"inputs\": {\"count\": {\"type\": \"int\"}, \"gold\": {\"type\": \"int\"}, \"title\": {\"type\": \"string\"}},",
        1,
    )
    .replacen(
        "\"ready\": {\"params\": []},",
        "\"ready\": {\"params\": []},\n    \"holds\": {\"params\": [{\"name\": \"item\", \"type\": \"registry:item\"}]},",
        1,
    )
    .replacen(
        "\"ping\": {\"modes\": [\"immediate\"], \"params\": []},",
        "\"ping\": {\"modes\": [\"immediate\"], \"params\": []},\n    \"give\": {\"modes\": [\"immediate\"], \"params\": [{\"name\": \"item\", \"type\": \"registry:item\"}]},",
        1,
    )
}

/// Compiles `main` (and `side`, when given) against [`spec_schema`] and
/// returns the diagnostic codes in report order.
fn codes(main: &str, side: Option<&str>) -> Vec<String> {
    diagnostics(main, side)
        .iter()
        .map(|diagnostic| diagnostic.code.as_str().to_owned())
        .collect()
}

fn diagnostics(main: &str, side: Option<&str>) -> Vec<recite_core::Diagnostic> {
    let schema = load_schema_manifest_str(SCHEMA_PATH, &spec_schema())
        .schema
        .unwrap_or_else(|| panic!("the extended generated schema is valid"));
    let mut inputs = vec![CompileInput::new("dialogue/main.recite", main)];
    if let Some(side) = side {
        inputs.push(CompileInput::new("dialogue/side.recite", side));
    }
    let report = CompileRequest::new(
        inputs,
        CompileOptions::new(
            CompilerVersion::new("0.0.1").unwrap_or_else(|error| panic!("{error}")),
            CompiledAssetId::new("spec.recitec").unwrap_or_else(|error| panic!("{error}")),
            SourceMapId::new("spec.recitec.map").unwrap_or_else(|error| panic!("{error}")),
            schema.canonical_fingerprint(),
        ),
        Some(&schema),
    )
    .asset()
    .unwrap_or_else(|error| panic!("compile does not hard fail: {error}"));
    report.diagnostics
}

/// Wraps `body` in a default block.
fn block(body: &str) -> String {
    format!(":: start default\n{body}")
}

macro_rules! rejects {
    ($($name:ident: $source:expr => [$($code:literal),+];)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(codes(AsRef::<str>::as_ref(&$source), None), [$($code),+]);
            }
        )+
    };
}

#[test]
fn the_valid_baseline_compiles_cleanly() {
    let source = block(concat!(
        "> speaker=s0 bind=(count:int=$count) @l_ok\n",
        "  Count {count}.\n",
        ":if flag(player) and not ready()\n",
        "  ! immediate note(rhea)\n",
        ":match stage(player)\n",
        "  :case early\n",
        "    ! deferred note(player)\n",
        "  :case _\n",
        "    ! blocking grant(player)\n",
        "? requires=(ready()) @c_ok\n",
        "  Go.\n",
        "  -> dialogue/side.recite::other\n",
    ));
    assert_eq!(
        codes(&source, Some(":: other\n> @l_other\n  Other.\n")),
        Vec::<String>::new()
    );
}

// Missing, malformed and duplicate line and choice IDs.
rejects! {
    line_without_id: block(">\n  Hi.\n") => ["RECITE_ID001"];
    choice_without_id: block("?\n  Go.\n  -> END\n") => ["RECITE_ID002"];
    malformed_id: block("> @Bad\n  Hi.\n") => ["RECITE_ID007"];
    duplicate_line_id: block("> @l_a\n  One.\n> @l_a\n  Two.\n") => ["RECITE_ID003"];
    choices_share_id: block("? @c_a\n  Go.\n  -> END\n? @c_a\n  Stop.\n  -> END\n")
        => ["RECITE_ID004"];
    line_and_choice_share_id: block("> @l_a\n  One.\n? @l_a\n  Go.\n  -> END\n")
        => ["RECITE_ID004"];
}

// One default block, and no unknown divert targets.
rejects! {
    no_default_block: ":: start\n> @l_a\n  A.\n" => ["RECITE_VALIDATE005"];
    two_default_blocks: format!("{}:: again default\n> @l_b\n  B.\n", block("> @l_a\n  A.\n"))
        => ["RECITE_VALIDATE006"];
    unknown_block_target: block("-> nowhere\n") => ["RECITE_VALIDATE007"];
    unknown_file_target: block("-> dialogue/missing.recite::start\n") => ["RECITE_VALIDATE007"];
    unknown_choice_target: block("? @c_a\n  Go.\n  -> nowhere\n") => ["RECITE_VALIDATE007"];
    choice_without_target: block("? @c_a\n  Go.\n") => ["RECITE_VALIDATE012"];
}

// Condition functions and their arguments.
rejects! {
    unknown_condition: block(":if missing()\n  -> END\n") => ["RECITE_VALIDATE034"];
    condition_wrong_arity: block(":if flag()\n  -> END\n") => ["RECITE_VALIDATE035"];
    condition_wrong_argument_type: block(":if flag(3)\n  -> END\n") => ["RECITE_VALIDATE036"];
    condition_invalid_enum_value: block(":if flag(nobody)\n  -> END\n") => ["RECITE_VALIDATE037"];
    enum_condition_in_if: block(":if mood()\n  -> END\n") => ["RECITE_VALIDATE038"];
    enum_condition_in_requires: block("? requires=(mood()) @c_a\n  Go.\n  -> END\n")
        => ["RECITE_VALIDATE038"];
    boolean_scrutinee: block(":match ready()\n  :case _\n    -> END\n") => ["RECITE_VALIDATE038"];
}

// `:match` arms.
rejects! {
    undeclared_variant: block(":match mood()\n  :case sleepy\n    -> END\n  :case _\n    -> END\n")
        => ["RECITE_VALIDATE054"];
    non_exhaustive_match: block(":match mood()\n  :case calm\n    -> END\n") => ["RECITE_VALIDATE055"];
    duplicate_variant_arm: block(
        ":match mood()\n  :case calm\n    -> END\n  :case calm\n    -> END\n  :case _\n    -> END\n"
    ) => ["RECITE_VALIDATE052"];
    arm_after_wildcard: block(":match mood()\n  :case _\n    -> END\n  :case calm\n    -> END\n")
        => ["RECITE_VALIDATE053"];
    second_wildcard: block(":match mood()\n  :case _\n    -> END\n  :case _\n    -> END\n")
        => ["RECITE_VALIDATE053"];
}

// Effect functions, arguments and modes.
rejects! {
    unknown_effect: block("! immediate missing()\n") => ["RECITE_VALIDATE017"];
    effect_wrong_arity: block("! immediate note()\n") => ["RECITE_VALIDATE018"];
    effect_wrong_argument_type: block("! immediate note(3)\n") => ["RECITE_VALIDATE019"];
    effect_invalid_enum_value: block("! immediate note(nobody)\n") => ["RECITE_VALIDATE021"];
    effect_unsupported_mode: block("! deferred ping()\n") => ["RECITE_VALIDATE020"];
    effect_unknown_argument_name: block("! immediate pass(from=rhea, too=player)\n")
        => ["RECITE_VALIDATE056"];
    effect_argument_named_twice: block("! immediate pass(from=rhea, from=player)\n")
        => ["RECITE_VALIDATE057"];
    effect_argument_by_position_and_name: block("! immediate pass(rhea, from=player)\n")
        => ["RECITE_VALIDATE057"];
    effect_missing_named_argument: block("! immediate pass(to=rhea)\n") => ["RECITE_VALIDATE058"];
    effect_named_argument_without_parameters: block("! immediate ping(who=rhea)\n")
        => ["RECITE_VALIDATE018"];
    effect_wrong_named_value: block("! immediate pass(to=nobody, from=rhea)\n")
        => ["RECITE_VALIDATE021"];
    condition_unknown_argument_name: block(":if flag(whom=rhea)\n  -> END\n")
        => ["RECITE_VALIDATE056"];
}

// Interpolation bindings and plural lines.
rejects! {
    undeclared_placeholder: block("> @l_a\n  Hi {name}.\n") => ["RECITE_VALIDATE045"];
    unused_binding: block("> bind=(count:int=$count) @l_a\n  Hi.\n") => ["RECITE_VALIDATE045"];
    plural_without_count: block("> @l_a\n  One.\n  | Many.\n") => ["RECITE_VALIDATE046"];
    plural_input_not_int: block("> plural=title @l_a\n  One.\n  | Many.\n")
        => ["RECITE_VALIDATE046"];
    undeclared_plural_input: block("> plural=missing @l_a\n  One.\n  | Many.\n")
        => ["RECITE_VALIDATE045"];
    count_reading_another_plural_input: block(
        "> plural=gold @l_a\n  One.\n  | {count} of them.\n"
    ) => ["RECITE_VALIDATE046"];
    placeholder_with_whitespace: block("> bind=(count:int=$count) @l_a\n  Hi { count }.\n")
        => ["RECITE_VALIDATE045"];
    placeholder_spanning_markup: block(
        "> bind=(count:int=$count) @l_a\n  [slow]Hi {co[/slow]unt}.\n"
    ) => ["RECITE_VALIDATE045"];
    third_plural_form: block(
        "> bind=(count:int=$count) @l_a\n  One.\n  | Many {count}.\n  | More {count}.\n"
    ) => ["RECITE_PARSE020"];
    prose_after_plural_form: block(
        "> bind=(count:int=$count) @l_a\n  One.\n  | Many {count}.\n  More many.\n"
    ) => ["RECITE_PARSE020"];
    plural_form_after_second_body_line: block(
        "> bind=(count:int=$count) @l_a\n  One.\n  Still one.\n  | Many {count}.\n"
    ) => ["RECITE_PARSE020"];
    plural_form_after_blank_line: block(
        "> bind=(count:int=$count) @l_a\n  One.\n\n  | Many {count}.\n"
    ) => ["RECITE_PARSE020"];
}

// One indent width per body.
rejects! {
    mixed_indent_widths: block(":if ready()\n  > @l_a\n    A.\n   > @l_b\n     B.\n")
        => ["RECITE_PARSE007", "RECITE_PARSE007"];
}

// Balanced, known and correctly nested inline markup, with source spans.
rejects! {
    unknown_markup_tag: block("> @l_a\n  [loud]Hi.[/loud]\n")
        => ["RECITE_VALIDATE022", "RECITE_VALIDATE022"];
    closing_tag_without_opening: block("> @l_a\n  Hi.[/slow]\n") => ["RECITE_VALIDATE023"];
    missing_closing_tag: block("> @l_a\n  [slow]Hi.\n") => ["RECITE_VALIDATE024"];
    nesting_a_tag_that_forbids_it: block("> @l_a\n  [shake][shake]Hi.[/shake][/shake]\n")
        => ["RECITE_VALIDATE025"];
}

#[test]
fn invalid_markup_is_reported_at_its_tag() {
    // Each unknown tag, opening and closing, is reported at its name.
    let starts: Vec<_> = diagnostics(&block("> @l_a\n  Well [loud]hi[/loud].\n"), None)
        .iter()
        .map(|diagnostic| (diagnostic.span.start.line(), diagnostic.span.start.column()))
        .collect();
    assert_eq!(starts, [(3, 9), (3, 18)]);
}

// A translation must keep its source's placeholders.
#[test]
fn translations_with_missing_renamed_or_extra_placeholders() {
    use recite_core::po::{PoDiagnosticKind, PoDocument};

    for (translation, expected) in [
        ("Bonjour.", "missing {name}"),
        ("Bonjour {nom}.", "extra {nom}"),
        ("Bonjour {name} {extra}.", "extra {extra}"),
    ] {
        let catalogue =
            format!("msgctxt \"l_a\"\nmsgid \"Hello {{name}}.\"\nmsgstr \"{translation}\"\n");
        let error = PoDocument::parse(&catalogue)
            .err()
            .unwrap_or_else(|| panic!("`{translation}` must be rejected"));
        assert!(
            matches!(error.kind(), PoDiagnosticKind::PlaceholderMismatch(detail) if detail.contains(expected)),
            "{translation}: {:?}",
            error.kind()
        );
    }
}

// A translation must keep its source's markup tags.
#[test]
fn translations_that_drop_or_add_markup() {
    use recite_core::po::{PoDiagnosticKind, PoDocument};

    let rejected = |translation: &str| {
        let catalogue =
            format!("msgctxt \"l_a\"\nmsgid \"[slow]Hello.[/slow]\"\nmsgstr \"{translation}\"\n");
        PoDocument::parse(&catalogue)
            .err()
            .map(|error| error.kind().clone())
            .unwrap_or_else(|| panic!("`{translation}` must be rejected"))
    };
    assert!(
        matches!(rejected("Bonjour."), PoDiagnosticKind::MarkupMissingTag(tag) if tag == "slow")
    );
    assert!(matches!(
        rejected("[slow]Bonjour.[/slow] [shake]!"),
        PoDiagnosticKind::MarkupUnknownTag(tag) if tag == "shake"
    ));
}

// Choice clauses.
rejects! {
    trailing_choice_if: block("? @c_a if ready()\n  Go.\n  -> END\n") => ["RECITE_PARSE018"];
    unsupported_choice_visibility: block("? show_if=(ready()) @c_a\n  Go.\n  -> END\n? otherwise @c_b\n  Wait.\n  -> END\n")
        => ["RECITE_VALIDATE063", "RECITE_VALIDATE063"];
    fallback_choice_availability: block("? otherwise requires=(ready()) reason=not_yet @c_a\n  Go.\n  -> END\n? show_if=(ready()) @c_b\n  Wait.\n  -> END\n")
        => ["RECITE_VALIDATE063", "RECITE_VALIDATE064", "RECITE_VALIDATE064", "RECITE_VALIDATE063"];
    orphan_choice_fallback: block("? otherwise @c_a\n  Go.\n  -> END\n")
        => ["RECITE_VALIDATE063", "RECITE_VALIDATE065"];
    unreachable_choice_fallback: block("? requires=(ready()) @c_a\n  Go.\n  -> END\n? otherwise @c_b\n  Wait.\n  -> END\n")
        => ["RECITE_VALIDATE063", "RECITE_VALIDATE066"];
    duplicate_choice_fallback: block("? otherwise @c_a\n  Go.\n  -> END\n? otherwise @c_b\n  Wait.\n  -> END\n? show_if=(ready()) @c_c\n  Stay.\n  -> END\n")
        => ["RECITE_VALIDATE063", "RECITE_VALIDATE063", "RECITE_VALIDATE067", "RECITE_VALIDATE063"];
    missing_choice_fallback: block("? show_if=(ready()) @c_a\n  Go.\n  -> END\n")
        => ["RECITE_VALIDATE063", "RECITE_VALIDATE068"];
    undeclared_reason: block("? requires=(ready()) reason=missing @c_a\n  Go.\n  -> END\n")
        => ["RECITE_VALIDATE039"];
    parameterised_reason: block("? requires=(ready()) reason=needs @c_a\n  Go.\n  -> END\n")
        => ["RECITE_VALIDATE040"];
}

// Metadata values and interpolation bindings.
rejects! {
    runtime_bound_metadata_value: block("> tone=$mood @l_a\n  Hi.\n") => ["RECITE_PARSE008"];
    unknown_binding_type: block("> bind=(count:char=$count) @l_a\n  Hi {count}.\n") => ["RECITE_PARSE008"];
    plural_count_not_int: block("> bind=(count:string=$count) @l_a\n  One.\n  | Many {count}.\n")
        => ["RECITE_VALIDATE046"];
}

// Registry values.
rejects! {
    condition_invalid_registry_value: block(":if holds(sword)\n  -> END\n") => ["RECITE_VALIDATE037"];
    effect_invalid_registry_value: block("! immediate give(sword)\n") => ["RECITE_VALIDATE021"];
}
