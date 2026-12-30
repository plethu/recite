use recite_compiler::validation::{
    ProjectCompleteness, ValidationInput, ValidationParticipation, validate_inputs,
    validate_source_files,
};
use recite_core::{
    SourceRecoveryClass,
    schema::{ProjectSchema, load_schema_manifest_str},
};
use recite_parser::parse;

fn participated<'a>(source_file: &'a recite_core::ast::SourceFile) -> ValidationInput<'a> {
    ValidationInput::all_complete(source_file)
}

fn lower_clean(path: &str, source: &str) -> recite_core::ast::SourceFile {
    let lowered = parse(path, source).lower_source_file();
    assert!(
        lowered.diagnostics.is_empty(),
        "test fixture must parse/lower cleanly: {:?}",
        lowered.diagnostics
    );
    lowered.source_file
}

fn generated_manifest_schema() -> ProjectSchema {
    load_schema_manifest_str(
        "fixtures/schema/valid/generated_manifest.json",
        include_str!("../../../../fixtures/schema/valid/generated_manifest.json"),
    )
    .schema
    .expect("valid generated manifest fixture")
}

fn codes(report: &recite_compiler::validation::ValidationReport) -> Vec<&str> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect()
}

#[test]
fn all_complete_participation_preserves_schema_and_schema_free_reports() {
    let schema = generated_manifest_schema();
    let source = lower_clean(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> portrait=1 @ffee6p8\n",
            "  [unknown]Hello {name}.\n",
            "! immediate missing_effect()\n",
        ),
    );
    let files = [source];
    let inputs = [participated(&files[0])];

    assert_eq!(
        validate_source_files(&files),
        validate_inputs(&inputs, None, ProjectCompleteness::Complete)
    );
    assert_eq!(
        validate_inputs(
            files.iter().map(ValidationInput::all_complete),
            Some(&schema),
            ProjectCompleteness::Complete
        ),
        validate_inputs(&inputs, Some(&schema), ProjectCompleteness::Complete)
    );
}

#[test]
fn all_complete_participation_preserves_ordering_for_reversed_inputs() {
    let schema = generated_manifest_schema();
    let first = lower_clean(
        "dialogue/zeta.recite",
        concat!(
            ":: zeta default\n",
            "> unknown=1 @ffee6p8\n",
            "  [unknown]Hello.\n",
        ),
    );
    let second = lower_clean(
        "dialogue/alpha.recite",
        concat!(":: alpha\n", "> @rthh7ab\n", "  Hello.\n",),
    );
    let files = [first, second];
    let forward = [participated(&files[0]), participated(&files[1])];
    let reversed = [participated(&files[1]), participated(&files[0])];

    assert_eq!(
        validate_source_files(&files),
        validate_inputs(&forward, None, ProjectCompleteness::Complete)
    );
    assert_eq!(
        validate_inputs(
            files.iter().map(ValidationInput::all_complete),
            Some(&schema),
            ProjectCompleteness::Complete
        ),
        validate_inputs(&reversed, Some(&schema), ProjectCompleteness::Complete)
    );
}

#[test]
fn incomplete_target_definitions_make_reference_lookup_indeterminate() {
    let source = lower_clean(
        "dialogue/start.recite",
        ":: start default\n-> dialogue/target.recite::missing\n",
    );
    let target = lower_clean("dialogue/target.recite", ":: target\n");
    let target_participation = ValidationParticipation::all_complete()
        .with_incomplete(SourceRecoveryClass::BlockDefinitions);
    let files = [source, target];
    let inputs = [
        participated(&files[0]),
        ValidationInput::new(&files[1], target_participation),
    ];

    assert!(
        validate_inputs(&inputs, None, ProjectCompleteness::Complete)
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code.as_str() != "RECITE_VALIDATE007")
    );

    let complete = [
        ValidationInput::all_complete(&files[0]),
        ValidationInput::all_complete(&files[1]),
    ];
    let report = validate_inputs(&complete, None, ProjectCompleteness::Complete);
    assert_eq!(codes(&report), ["RECITE_VALIDATE007"]);
}

#[test]
fn same_path_incomplete_definitions_are_indeterminate_in_both_input_orders() {
    let source = lower_clean(
        "dialogue/start.recite",
        ":: start default\n-> dialogue/target.recite::missing\n",
    );
    let complete_target = lower_clean("dialogue/target.recite", ":: known\n");
    let incomplete_target = lower_clean("dialogue/target.recite", ":: recovered\n");
    let incomplete = ValidationParticipation::all_complete()
        .with_incomplete(SourceRecoveryClass::BlockDefinitions);
    let complete_first = [
        participated(&source),
        ValidationInput::all_complete(&complete_target),
        ValidationInput::new(&incomplete_target, incomplete),
    ];
    let incomplete_first = [
        participated(&source),
        ValidationInput::new(&incomplete_target, incomplete),
        ValidationInput::all_complete(&complete_target),
    ];

    let complete_first_report =
        validate_inputs(&complete_first, None, ProjectCompleteness::Complete);
    let incomplete_first_report =
        validate_inputs(&incomplete_first, None, ProjectCompleteness::Complete);
    assert_eq!(complete_first_report, incomplete_first_report);
    assert!(codes(&complete_first_report).contains(&"RECITE_VALIDATE010"));
    assert!(!codes(&complete_first_report).contains(&"RECITE_VALIDATE007"));
}

#[test]
fn incomplete_classes_do_not_suppress_unrelated_clean_file_diagnostics() {
    let clean = lower_clean(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> unknown=1 @ffee6p8\n",
            "  [unknown]Hello.\n",
            ":if missing_condition()\n",
            "  > @rthh7ab\n",
            "    Gated.\n",
            "! immediate missing_effect()\n",
        ),
    );
    let unrelated = lower_clean(
        "dialogue/other.recite",
        concat!(
            ":: other\n",
            "> unknown=1 @bqyvpqq\n",
            "  [ghost]Other.\n",
            ":if missing_condition()\n",
            "  > @z0g6c80\n",
            "    Nested.\n",
            "! immediate missing_effect()\n",
        ),
    );
    let incomplete = ValidationParticipation::all_complete()
        .with_incomplete(SourceRecoveryClass::Metadata)
        .with_incomplete(SourceRecoveryClass::ConditionFunctions)
        .with_incomplete(SourceRecoveryClass::EffectFunctions)
        .with_incomplete(SourceRecoveryClass::InlineMarkup);
    let files = [clean, unrelated];
    let inputs = [
        participated(&files[0]),
        ValidationInput::new(&files[1], incomplete),
    ];

    let report = validate_inputs(
        &inputs,
        Some(&ProjectSchema::empty_v1()),
        ProjectCompleteness::Complete,
    );
    assert_eq!(
        codes(&report),
        [
            "RECITE_VALIDATE026",
            "RECITE_VALIDATE022",
            "RECITE_VALIDATE034",
            "RECITE_VALIDATE017",
        ]
    );
}

#[test]
fn incomplete_ast_structure_suppresses_interpolation_diagnostics() {
    let source = lower_clean(
        "dialogue/start.recite",
        concat!(":: start default\n", "> @ffee6p8\n", "  Hello {missing}.\n",),
    );
    let schema = ProjectSchema::empty_v1();
    let complete = [participated(&source)];
    assert_eq!(
        codes(&validate_inputs(
            &complete,
            Some(&schema),
            ProjectCompleteness::Complete
        )),
        ["RECITE_VALIDATE045"]
    );

    let incomplete =
        ValidationParticipation::all_complete().with_incomplete(SourceRecoveryClass::AstStructure);
    let input = [ValidationInput::new(&source, incomplete)];
    assert_eq!(
        validate_inputs(&input, Some(&schema), ProjectCompleteness::Complete).diagnostics,
        []
    );
}

#[test]
fn incomplete_stable_ids_do_not_contribute_duplicate_or_echo_evidence() {
    let first = lower_clean(
        "dialogue/first.recite",
        ":: first default\n> @ffee6p8\n  First.\n",
    );
    let second = lower_clean(
        "dialogue/second.recite",
        ":: second\n> @ffee6p8\n  Second.\n",
    );
    let incomplete =
        ValidationParticipation::all_complete().with_incomplete(SourceRecoveryClass::StableIds);
    let files = [first, second];
    let inputs = [
        participated(&files[0]),
        ValidationInput::new(&files[1], incomplete),
    ];

    let report = validate_inputs(&inputs, None, ProjectCompleteness::Complete);
    assert!(
        codes(&report).is_empty(),
        "unexpected diagnostics: {report:?}"
    );

    let complete = [participated(&files[0]), participated(&files[1])];
    let report = validate_inputs(&complete, None, ProjectCompleteness::Complete);
    assert_eq!(codes(&report), ["RECITE_ID003"]);
}

#[test]
fn incomplete_project_keeps_same_file_id_duplicates_but_not_cross_file_duplicates() {
    let first = lower_clean(
        "dialogue/first.recite",
        concat!(
            ":: first default\n",
            "> @ffee6p8\n",
            "  First.\n",
            "? @rthh7ab\n",
            "  Choose.\n",
            "  -> END\n",
        ),
    );
    let second = lower_clean(
        "dialogue/second.recite",
        concat!(
            ":: second\n",
            "> @ffee6p8\n",
            "  Second.\n",
            "? @rthh7ab\n",
            "  Choose.\n",
            "  -> END\n",
        ),
    );
    let files = [first, second];
    let incomplete = [participated(&files[0]), participated(&files[1])];
    let incomplete_report = validate_inputs(&incomplete, None, ProjectCompleteness::Incomplete);
    assert!(
        incomplete_report.diagnostics.is_empty(),
        "cross-file IDs should be indeterminate: {incomplete_report:?}"
    );

    let local = lower_clean(
        "dialogue/local.recite",
        concat!(
            ":: local default\n",
            "> @ffee6p8\n",
            "  First.\n",
            "> @ffee6p8\n",
            "  Second.\n",
            "? @rthh7ab\n",
            "  Choose.\n",
            "  -> END\n",
            "? @rthh7ab\n",
            "  Again.\n",
            "  -> END\n",
        ),
    );
    let local_report = validate_inputs(
        &[participated(&local)],
        None,
        ProjectCompleteness::Incomplete,
    );
    assert_eq!(codes(&local_report), ["RECITE_ID003", "RECITE_ID004"]);
    assert_eq!(
        local_report.diagnostics[0].related_presentations[0]
            .span
            .start
            .line(),
        2
    );
    assert_eq!(
        local_report.diagnostics[1].related_presentations[0]
            .span
            .start
            .line(),
        6
    );

    let complete_report = validate_inputs(&incomplete, None, ProjectCompleteness::Complete);
    assert_eq!(codes(&complete_report), ["RECITE_ID003", "RECITE_ID004"]);
    for diagnostic in &complete_report.diagnostics {
        assert_eq!(
            diagnostic.related_presentations[0].span.file,
            "dialogue/first.recite"
        );
    }
}

#[test]
fn same_path_incomplete_stable_ids_suppress_duplicate_evidence_in_both_input_orders() {
    let complete_source = lower_clean(
        "dialogue/shared.recite",
        concat!(
            ":: start default\n",
            "> @ffee6p8\n",
            "  First.\n",
            "> @ffee6p8\n",
            "  Second.\n",
        ),
    );
    let incomplete_source = lower_clean("dialogue/shared.recite", ":: other\n");
    let incomplete =
        ValidationParticipation::all_complete().with_incomplete(SourceRecoveryClass::StableIds);
    let complete_first = [
        ValidationInput::all_complete(&complete_source),
        ValidationInput::new(&incomplete_source, incomplete),
    ];
    let incomplete_first = [
        ValidationInput::new(&incomplete_source, incomplete),
        ValidationInput::all_complete(&complete_source),
    ];

    let complete_first_report =
        validate_inputs(&complete_first, None, ProjectCompleteness::Complete);
    let incomplete_first_report =
        validate_inputs(&incomplete_first, None, ProjectCompleteness::Complete);
    assert_eq!(complete_first_report, incomplete_first_report);
    assert_eq!(codes(&complete_first_report), ["RECITE_VALIDATE010"]);
}

#[test]
fn incomplete_block_definitions_do_not_contribute_duplicate_evidence() {
    let first = lower_clean(
        "dialogue/first.recite",
        ":: shared default\n> @ffee6p8\n  First.\n",
    );
    let second = lower_clean(
        "dialogue/second.recite",
        ":: shared\n> @rthh7ab\n  Second.\n",
    );
    let incomplete = ValidationParticipation::all_complete()
        .with_incomplete(SourceRecoveryClass::BlockDefinitions);
    let files = [first, second];
    let inputs = [
        participated(&files[0]),
        ValidationInput::new(&files[1], incomplete),
    ];

    let report = validate_inputs(&inputs, None, ProjectCompleteness::Complete);
    assert!(
        codes(&report).is_empty(),
        "unexpected diagnostics: {report:?}"
    );

    let complete = [participated(&files[0]), participated(&files[1])];
    let report = validate_inputs(&complete, None, ProjectCompleteness::Complete);
    assert_eq!(codes(&report), ["RECITE_VALIDATE011"]);
    assert_eq!(
        report.diagnostics[0].related_presentations[0].span.file,
        "dialogue/first.recite"
    );
}

#[test]
fn incomplete_definitions_suppress_missing_default_but_complete_defaults_conflict() {
    let source = lower_clean("dialogue/start.recite", ":: start\n");
    let incomplete = ValidationParticipation::all_complete()
        .with_incomplete(SourceRecoveryClass::BlockDefinitions);
    let files = [source];
    let inputs = [ValidationInput::new(&files[0], incomplete)];
    assert!(validate_inputs(&inputs, None, ProjectCompleteness::Complete).is_ok());

    let complete = [participated(&files[0])];
    let report = validate_inputs(&complete, None, ProjectCompleteness::Complete);
    assert_eq!(validate_source_files(&files), report);
    assert_eq!(codes(&report), ["RECITE_VALIDATE005"]);
}

#[test]
fn unknown_choice_echo_is_indeterminate_until_all_stable_ids_are_complete() {
    let source = lower_clean(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @ffee6p8\n",
            "  Line.\n",
            "? echo=line(missing) @rthh7ab\n",
            "  Choose.\n",
            "  -> END\n",
        ),
    );
    let other = lower_clean("dialogue/other.recite", ":: other\n");
    let incomplete =
        ValidationParticipation::all_complete().with_incomplete(SourceRecoveryClass::StableIds);
    let files = [source, other];
    let inputs = [
        participated(&files[0]),
        ValidationInput::new(&files[1], incomplete),
    ];
    let report = validate_inputs(&inputs, None, ProjectCompleteness::Complete);
    assert!(
        codes(&report).is_empty(),
        "unexpected diagnostics: {report:?}"
    );

    let complete = [participated(&files[0]), participated(&files[1])];
    let report = validate_inputs(&complete, None, ProjectCompleteness::Complete);
    assert_eq!(codes(&report), ["RECITE_VALIDATE015"]);
}

#[test]
fn prompt_groups_require_each_participation_class_only_in_their_own_file() {
    let main = lower_clean(
        "dialogue/main.recite",
        ":: start default\n? show_if=(ready()) @c_a\n  Go.\n  -> END\n",
    );
    let other = lower_clean(
        "dialogue/other.recite",
        ":: other\n? otherwise @c_b\n  Wait.\n  -> END\n",
    );
    for class in [
        SourceRecoveryClass::AstStructure,
        SourceRecoveryClass::ConditionFunctions,
        SourceRecoveryClass::Metadata,
    ] {
        let incomplete = ValidationParticipation::all_complete().with_incomplete(class);
        let report = validate_inputs(
            [
                participated(&main),
                ValidationInput::new(&other, incomplete),
            ],
            None,
            ProjectCompleteness::Incomplete,
        );
        assert_eq!(
            codes(&report),
            [
                "RECITE_VALIDATE063",
                "RECITE_VALIDATE068",
                "RECITE_VALIDATE063"
            ],
            "{class:?}"
        );
    }
}
