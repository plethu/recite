use std::io::Cursor;

use super::support::{self, PROJECT_WORKFLOWS, lines, pr, summary, writer};
use gungraun_summary::either_or_both::EitherOrBoth;
use gungraun_summary::v7::{
    DhatMetric, EventKind, Metric, MetricKind, ToolMetricResults, ToolRegression,
};
use recite_perf::{Scope, Uncompared, check_summaries};

#[test]
fn accepts_complete_paired_profiles_including_zero_allocation_work() {
    check_summaries(
        Cursor::new(lines(&writer())),
        Scope::Writer,
        &Uncompared::default(),
    )
    .unwrap();
}

#[test]
fn bound_text_requires_the_authored_and_plural_prompt_batches() {
    let cases = [
        summary("prompt", "authored_64"),
        summary("prompt", "plural_64"),
    ];
    check_summaries(
        Cursor::new(lines(&cases)),
        Scope::BoundText,
        &Uncompared::default(),
    )
    .unwrap();
    for incomplete in [
        Vec::new(),
        vec![cases[0].clone()],
        vec![cases[0].clone(), cases[0].clone()],
        vec![cases[0].clone(), summary("prompt", "renamed")],
    ] {
        assert!(
            check_summaries(
                Cursor::new(lines(&incomplete)),
                Scope::BoundText,
                &Uncompared::default()
            )
            .is_err()
        );
    }
}

#[test]
fn rejects_missing_duplicate_and_unexpected_workloads() {
    let cases = writer();
    for missing in 0..cases.len() {
        let mut incomplete = cases.clone();
        incomplete.remove(missing);
        assert!(
            check_summaries(
                Cursor::new(lines(&incomplete)),
                Scope::Writer,
                &Uncompared::default()
            )
            .is_err()
        );
    }
    for incomplete in [
        Vec::new(),
        cases[..1].to_vec(),
        vec![cases[0].clone(), cases[0].clone()],
        vec![cases[0].clone(), summary("cold_script", "unknown")],
    ] {
        assert!(
            check_summaries(
                Cursor::new(lines(&incomplete)),
                Scope::Writer,
                &Uncompared::default()
            )
            .is_err()
        );
    }
}

#[test]
fn authoring_requires_each_schema_lsp_and_catalogue_case_with_paired_counters() {
    let cases = [
        "json_schema",
        "toml_schema",
        "schema_workspace_fork",
        "lsp_schema_actions",
        "lsp_change_saved_schema",
        "lsp_change_open_schema",
    ]
    .into_iter()
    .flat_map(|name| ["declarations_100", "declarations_1000"].map(|shape| summary(name, shape)))
    .chain(
        [
            "lsp_completion",
            "lsp_definition",
            "lsp_references",
            "lsp_document_symbols",
            "lsp_workspace_symbols",
            "lsp_publication",
        ]
        .into_iter()
        .flat_map(|name| ["wide", "dense"].map(|shape| summary(name, shape))),
    )
    .chain([
        summary("lsp_change", "files_40"),
        summary("lsp_change", "files_400"),
        summary("project_build", "files_40"),
        summary("project_build", "files_400"),
        summary("catalog_import", "cold_100"),
        summary("catalog_import", "populated_10000"),
        summary("catalog_coverage", "entries_100"),
        summary("catalog_coverage", "entries_1000"),
        summary("ui_labels", "static_1000"),
        summary("ui_labels", "parameters_1000"),
        summary("format_document", "beats_100"),
        summary("format_document", "beats_1000"),
        summary("editor_presentation", "beats_100"),
        summary("editor_presentation", "beats_1000"),
        summary("fixture_run", "visits_100"),
        summary("fixture_run", "visits_1000"),
        summary("dialogue_change_report", "scenes_10"),
        summary("dialogue_change_report", "scenes_100"),
        summary("dialogue_change_report", "unchanged_100"),
        summary("dialogue_change_report", "long_blocks_10"),
        summary("dialogue_script", "blocks_100"),
        summary("dialogue_script", "blocks_1000"),
        summary("untranslated_text", "blocks_100"),
        summary("untranslated_text", "blocks_1000"),
        summary("fixture_choices", "scenes_100"),
        summary("fixture_choices", "scenes_300"),
        summary("scene_reach", "topics_10"),
        summary("scene_reach", "topics_100"),
        summary("scene_reach", "optional_250"),
        summary("scene_reach", "scenes_10"),
        summary("scene_reach", "scenes_100"),
        summary("session_reload", "files_40"),
        summary("session_reload", "files_400"),
        summary("lsp_watched_files", "dialogue_40"),
        summary("lsp_watched_files", "dialogue_400"),
        summary("lsp_watched_files", "unrelated_40"),
        summary("lsp_watched_files", "unrelated_400"),
    ])
    .collect::<Vec<_>>();
    check_summaries(
        Cursor::new(lines(&cases)),
        Scope::Authoring,
        &Uncompared::default(),
    )
    .unwrap();
    for missing in 0..cases.len() {
        let mut incomplete = cases.clone();
        incomplete.remove(missing);
        assert!(
            check_summaries(
                Cursor::new(lines(&incomplete)),
                Scope::Authoring,
                &Uncompared::default()
            )
            .is_err()
        );
    }
    let mut extra = cases;
    extra.push(summary("lsp_unregistered", "wide"));
    assert!(
        check_summaries(
            Cursor::new(lines(&extra)),
            Scope::Authoring,
            &Uncompared::default()
        )
        .is_err()
    );
}

#[test]
fn full_scope_requires_medium_for_every_operation() {
    let mut cases = pr();
    let adapter = cases.pop().unwrap();
    assert!(
        check_summaries(
            Cursor::new(lines(&cases)),
            Scope::Pr,
            &Uncompared::default()
        )
        .is_err()
    );
    cases.push(adapter);
    let pr = lines(&cases);
    check_summaries(Cursor::new(&pr), Scope::Pr, &Uncompared::default()).unwrap();
    assert!(check_summaries(Cursor::new(&pr), Scope::Full, &Uncompared::default()).is_err());
    for function in PROJECT_WORKFLOWS {
        cases.push(summary(function, "medium"));
    }
    check_summaries(
        Cursor::new(lines(&cases)),
        Scope::Full,
        &Uncompared::default(),
    )
    .unwrap();
}

#[test]
fn workflow_source_count_case_cannot_be_renamed_or_duplicated() {
    for scope in [Scope::Pr, Scope::Full] {
        let fixtures: &[&str] = if matches!(scope, Scope::Pr) {
            &["small", "realistic"]
        } else {
            &["small", "realistic", "medium"]
        };
        let mut cases = Vec::new();
        for function in [
            "compile",
            "encode",
            "decode",
            "next_line",
            "localised_next",
            "choose",
            "traverse",
            "preview_recovery",
        ] {
            for id in fixtures {
                cases.push(summary(function, id));
            }
        }
        let case = summary("adapter_choice", "sources_400");
        cases.push(case.clone());
        check_summaries(Cursor::new(lines(&cases)), scope, &Uncompared::default()).unwrap();
        cases.push(case);
        assert!(
            check_summaries(Cursor::new(lines(&cases)), scope, &Uncompared::default()).is_err()
        );
        cases.pop();
        cases.pop();
        cases.push(summary("adapter_choice", "sources_40"));
        assert!(
            check_summaries(Cursor::new(lines(&cases)), scope, &Uncompared::default()).is_err()
        );
    }
}

#[test]
fn rejects_implicit_baseline_creation_schema_drift_and_malformed_json() {
    let mut cases = writer();
    cases[0].baselines.1 = None;
    assert!(
        check_summaries(
            Cursor::new(lines(&cases)),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );
    cases[0].baselines.1 = Some("control".into());
    cases[0].version = "8".into();
    assert!(
        check_summaries(
            Cursor::new(lines(&cases)),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );
    assert!(
        check_summaries(
            Cursor::new("{truncated"),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );
}

#[test]
fn rejects_missing_profiles_unpaired_and_empty_instruction_measurements() {
    let cases = writer();
    for remaining in [0, 1] {
        let mut incomplete = cases.clone();
        incomplete[0].profiles.0 = vec![incomplete[0].profiles.0[remaining].clone()];
        assert!(
            check_summaries(
                Cursor::new(lines(&incomplete)),
                Scope::Writer,
                &Uncompared::default()
            )
            .is_err()
        );
    }
    for values in [
        EitherOrBoth::Left(Metric::Int(100)),
        EitherOrBoth::Both(Metric::Int(0), Metric::Int(100)),
    ] {
        let mut incomplete = cases.clone();
        let ToolMetricResults::Callgrind(metrics) =
            &mut incomplete[0].profiles.0[0].data.total.metrics
        else {
            panic!("test profile must be Callgrind");
        };
        metrics.0.get_mut(&EventKind::Ir).unwrap().values = values;
        assert!(
            check_summaries(
                Cursor::new(lines(&incomplete)),
                Scope::Writer,
                &Uncompared::default()
            )
            .is_err()
        );
    }
    let mut duplicate = cases;
    let profile = duplicate[0].profiles.0[0].clone();
    duplicate[0].profiles.0.push(profile);
    assert!(
        check_summaries(
            Cursor::new(lines(&duplicate)),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );
}

#[test]
fn rejects_missing_heap_counters_and_unexpected_tool_profiles() {
    let mut cases = writer();
    let ToolMetricResults::Dhat(metrics) = &mut cases[0].profiles.0[1].data.total.metrics else {
        panic!("test profile must be DHAT");
    };
    metrics.0.shift_remove(&DhatMetric::TotalBytes);
    assert!(
        check_summaries(
            Cursor::new(lines(&cases)),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );
    cases[0].profiles.0[1].data.total.metrics = ToolMetricResults::None;
    assert!(
        check_summaries(
            Cursor::new(lines(&cases)),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );
}

#[test]
fn reported_regressions_fail_the_check_and_leave_the_input_artifact_intact() {
    let mut cases = writer();
    cases[0].profiles.0[0].data.total.regressions = vec![ToolRegression::Hard {
        metric: MetricKind::Callgrind(EventKind::Ir),
        display: None,
        unit: None,
        new: Metric::Int(100),
        diff: Metric::Int(99),
        limit: Metric::Int(1),
    }];
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("candidate.jsonl");
    let input = lines(&cases);
    std::fs::write(&path, &input).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_recite-perf"))
        .args(["check", "writer"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("regression")
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), input);
}

use recite_perf::check_heap_peaks;
use std::fs;

#[test]
fn whole_process_peak_budget_works_when_filtered_baseline_is_zero() {
    let directory = tempfile::tempdir().unwrap();
    let summary = support::summary("json_schema", "declarations_100");
    let profiles = directory.path().join("profiles");
    let logs = profiles.join("workflows/workflows/json_schema.declarations_100");
    fs::create_dir_all(&logs).unwrap();
    let candidate = logs.join("dhat.json_schema.declarations_100.log");
    let control = logs.join("dhat.json_schema.declarations_100.log.base@control");
    let input = support::lines(&[summary]);
    let check = || check_heap_peaks(Cursor::new(&input), &profiles, &Uncompared::default());
    fs::write(
        &control,
        "==9331== At t-gmax: 101,314 bytes in 1,214 blocks\n",
    )
    .unwrap();
    fs::write(
        &candidate,
        "==9592== At t-gmax: 103,511 bytes in 592 blocks\n",
    )
    .unwrap();
    check().unwrap();
    fs::write(&candidate, "At t-gmax: 111,445 bytes in 1 blocks").unwrap();
    check().unwrap(); // floor(101314 * 1.10)
    fs::write(&candidate, "At t-gmax: 111,446 bytes in 1 blocks").unwrap();
    assert!(check().unwrap_err().to_string().contains("regressed"));
    fs::write(&candidate, "invalid profile").unwrap();
    assert!(check().is_err());
    fs::remove_file(&control).unwrap();
    assert!(check().is_err());
}
