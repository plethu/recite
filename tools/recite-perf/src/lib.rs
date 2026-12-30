//! Coverage checks around the upstream Gungraun measurement/report owner.
mod heap_peak;
mod uncompared;
pub use heap_peak::check_heap_peaks;
pub use uncompared::{SourceRead, Uncompared};

use std::collections::BTreeSet;
use std::io::BufRead;

use gungraun_summary::either_or_both::EitherOrBoth;
use gungraun_summary::v7::{BenchmarkSummary, DhatMetric, EventKind, Metric, ToolMetricResults};

#[derive(Clone, Copy, Debug)]
pub enum Scope {
    Pr,
    Full,
    Writer,
    BoundText,
    Authoring,
    Prose,
}

fn expected(scope: Scope) -> BTreeSet<String> {
    if matches!(scope, Scope::Authoring) {
        return [
            "json_schema",
            "toml_schema",
            "schema_workspace_fork",
            "lsp_schema_actions",
            "lsp_change_saved_schema",
            "lsp_change_open_schema",
        ]
        .into_iter()
        .flat_map(|operation| {
            ["declarations_100", "declarations_1000"].map(|shape| format!("{operation}/{shape}"))
        })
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
            .flat_map(|operation| ["wide", "dense"].map(|shape| format!("{operation}/{shape}"))),
        )
        .chain(["catalog_import/cold_100", "catalog_import/populated_10000"].map(str::to_owned))
        .chain(
            [
                "lsp_change/files_40",
                "lsp_change/files_400",
                "project_build/files_40",
                "project_build/files_400",
                "project_import/single_scene",
                "project_import/multi_scene",
            ]
            .map(str::to_owned),
        )
        .chain(
            [
                "catalog_coverage/entries_100",
                "catalog_coverage/entries_1000",
            ]
            .map(str::to_owned),
        )
        .chain(["ui_labels/static_1000", "ui_labels/parameters_1000"].map(str::to_owned))
        .chain(["format_document/beats_100", "format_document/beats_1000"].map(str::to_owned))
        .chain(
            [
                "editor_presentation/beats_100",
                "editor_presentation/beats_1000",
                "fixture_run/visits_100",
                "fixture_run/visits_1000",
                "dialogue_change_report/scenes_10",
                "dialogue_change_report/scenes_100",
                "dialogue_change_report/unchanged_100",
                "dialogue_change_report/long_blocks_10",
                "dialogue_script/blocks_100",
                "dialogue_script/blocks_1000",
                "untranslated_text/blocks_100",
                "untranslated_text/blocks_1000",
                "fixture_choices/scenes_100",
                "fixture_choices/scenes_300",
                "scene_reach/topics_10",
                "scene_reach/topics_100",
                "scene_reach/optional_250",
                "scene_reach/scenes_10",
                "scene_reach/scenes_100",
                "session_reload/files_40",
                "session_reload/files_400",
                "lsp_watched_files/dialogue_40",
                "lsp_watched_files/dialogue_400",
                "lsp_watched_files/unrelated_40",
                "lsp_watched_files/unrelated_400",
            ]
            .map(str::to_owned),
        )
        .collect();
    }
    if matches!(scope, Scope::Prose) {
        return [
            "prose_clean/clean_50",
            "prose_files/files_4",
            "prose_edit/lines_200",
            "prose_edit/lines_1200",
        ]
        .map(str::to_owned)
        .into_iter()
        .collect();
    }
    if matches!(scope, Scope::BoundText) {
        return ["prompt/authored_64", "prompt/plural_64"]
            .map(str::to_owned)
            .into_iter()
            .collect();
    }
    if matches!(scope, Scope::Writer) {
        return [
            "preview_start/passages_1000",
            "preview_start/passages_10000",
            "cold_script/effects_1000",
            "cold_script/effects_10000",
            "changed_draft/wide",
            "changed_draft/dense",
            "accepted_draft/wide",
            "accepted_draft/dense",
            "completion_replacement/wide",
            "completion_replacement/dense",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
    }
    let fixtures: &[&str] = if matches!(scope, Scope::Full) {
        &["small", "realistic", "medium"]
    } else {
        &["small", "realistic"]
    };
    [
        "compile",
        "encode",
        "decode",
        "next_line",
        "localised_next",
        "choose",
        "traverse",
        "preview_recovery",
    ]
    .into_iter()
    .flat_map(|function| {
        fixtures
            .iter()
            .map(move |fixture| format!("{function}/{fixture}"))
    })
    .chain(
        [
            "adapter_choice/sources_400",
            "scrollback_append/scrollback_short",
            "scrollback_append/scrollback_long",
            "scrollback_recent/scrollback_short",
            "scrollback_recent/scrollback_long",
        ]
        .map(str::to_owned),
    )
    .collect()
}

/// Reject missing/duplicate workloads, absent controls, missing counters and regressions.
///
/// Gungraun intentionally creates a baseline when a requested one is missing. CI must instead
/// require comparisons, including for a newly added workload or renamed benchmark. The one
/// exception is `uncompared`: the cases the control can't run. Those still need the candidate's
/// counters.
pub fn check_summaries(
    reader: impl BufRead,
    scope: Scope,
    uncompared: &Uncompared,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut seen = BTreeSet::new();
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let summary: BenchmarkSummary = serde_json::from_str(&line)?;
        let pairing = if uncompared.contains(&summary) {
            Pairing::CandidateOnly
        } else {
            Pairing::WithControl
        };
        if summary.version != "7"
            || (pairing == Pairing::WithControl
                && summary.baselines.1.as_deref() != Some("control"))
        {
            return Err("comparison schema or named control differs".into());
        }
        let id = summary
            .id
            .as_deref()
            .ok_or("benchmark identity is missing")?;
        let key = format!("{}/{id}", summary.function_name);
        if !seen.insert(key.clone()) {
            return Err(format!("duplicate workload: {key}").into());
        }
        check_metrics(&summary, pairing).map_err(|error| format!("{key}: {error}"))?;
    }
    let expected = expected(scope);
    if seen != expected {
        return Err(format!(
            "workload coverage differs: missing {:?}; unexpected {:?}",
            expected.difference(&seen).collect::<Vec<_>>(),
            seen.difference(&expected).collect::<Vec<_>>()
        )
        .into());
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pairing {
    WithControl,
    CandidateOnly,
}

/// The candidate's measurement, and the control's unless the control can't run the workload.
fn paired(
    values: &EitherOrBoth<Metric>,
    pairing: Pairing,
) -> Result<(u64, Option<u64>), Box<dyn std::error::Error>> {
    match (values, pairing) {
        (EitherOrBoth::Both(Metric::Int(new), Metric::Int(old)), Pairing::WithControl) => {
            Ok((*new, Some(*old)))
        }
        (
            EitherOrBoth::Left(Metric::Int(new)) | EitherOrBoth::Both(Metric::Int(new), _),
            Pairing::CandidateOnly,
        ) => Ok((*new, None)),
        _ => Err("counter is missing its control or candidate integer measurement".into()),
    }
}

fn check_metrics(
    summary: &BenchmarkSummary,
    pairing: Pairing,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut instructions = false;
    let mut heap = false;
    for profile in &summary.profiles.0 {
        let total = &profile.data.total;
        if !total.regressions.is_empty() {
            return Err(format!(
                "regression in {}: {:?}",
                summary.function_name, total.regressions
            )
            .into());
        }
        match &total.metrics {
            ToolMetricResults::Callgrind(metrics) => {
                if instructions {
                    return Err("duplicate instruction profile".into());
                }
                let (new, old) = paired(
                    &metrics
                        .0
                        .get(&EventKind::Ir)
                        .ok_or("instruction counter missing")?
                        .values,
                    pairing,
                )?;
                if new == 0 || old == Some(0) {
                    return Err("instruction measurement is empty".into());
                }
                instructions = true;
            }
            ToolMetricResults::Dhat(metrics) => {
                if heap {
                    return Err("duplicate heap profile".into());
                }
                for metric in [
                    DhatMetric::TotalBytes,
                    DhatMetric::TotalBlocks,
                    DhatMetric::AtTGmaxBytes,
                ] {
                    paired(
                        &metrics.0.get(&metric).ok_or("heap counter missing")?.values,
                        pairing,
                    )?;
                }
                heap = true;
            }
            _ => return Err("unexpected profiling tool".into()),
        }
    }
    if !instructions || !heap {
        return Err("instruction or heap profile missing".into());
    }
    Ok(())
}
