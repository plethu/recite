use std::io::BufRead;

use gungraun_summary::either_or_both::EitherOrBoth;
use gungraun_summary::v7::{
    BenchmarkKind, BenchmarkSummary, DhatMetric, EventKind, Metric, MetricResult, MetricResults,
    Profile, ProfileData, ProfileTotal, Profiles, Tool, ToolMetricResults,
};
use recite_perf::{DecodeAssetSizes, Scope, Uncompared};

pub(super) fn check_summaries(
    reader: impl BufRead,
    scope: Scope,
    uncompared: &Uncompared,
) -> Result<(), Box<dyn std::error::Error>> {
    let assets = DecodeAssetSizes::read(
        &br#"[
            {"fixture": "small", "asset_bytes": 1024},
            {"fixture": "realistic:v1-pack", "asset_bytes": 1024},
            {"fixture": "medium", "asset_bytes": 1024}
        ]"#[..],
    )?;
    recite_perf::check_summaries(reader, scope, uncompared, &assets)
}

fn measurement(new: u64, old: u64) -> MetricResult {
    MetricResult {
        change: None,
        values: EitherOrBoth::Both(Metric::Int(new), Metric::Int(old)),
    }
}

fn profile(tool: Tool, metrics: ToolMetricResults) -> Profile {
    Profile {
        data: ProfileData {
            parts: Vec::new(),
            total: ProfileTotal {
                metrics,
                regressions: Vec::new(),
            },
        },
        delay_ns: None,
        duration_ns: 1,
        process_ns: 1,
        setup_ns: None,
        started_at: "2026-10-10T00:00:00Z".into(),
        teardown_ns: None,
        tool,
    }
}

pub(super) fn summary(function: &str, id: &str) -> BenchmarkSummary {
    BenchmarkSummary {
        baselines: (None, Some("control".into())),
        benchmark_exe: "benchmark".into(),
        benchmark_file: "workflows.rs".into(),
        description: None,
        duration_ns: 1,
        function_name: function.into(),
        group: "workflows".into(),
        id: Some(id.into()),
        kind: BenchmarkKind::LibraryBenchmark,
        module_path: format!("workflows::{function}"),
        output_dir: "profiles".into(),
        package_dir: "tools/recite-perf".into(),
        profiles: Profiles(vec![
            profile(
                Tool::Callgrind,
                ToolMetricResults::Callgrind(MetricResults(
                    [(EventKind::Ir, measurement(100, 100))].into(),
                )),
            ),
            profile(
                Tool::DHAT,
                ToolMetricResults::Dhat(MetricResults(
                    [
                        (DhatMetric::TotalBytes, measurement(0, 0)),
                        (DhatMetric::TotalBlocks, measurement(0, 0)),
                        (DhatMetric::AtTGmaxBytes, measurement(0, 0)),
                    ]
                    .into(),
                )),
            ),
        ]),
        project_root: "/benchmark".into(),
        started_at: "2026-10-10T00:00:00Z".into(),
        version: "7".into(),
    }
}

pub(super) fn lines(summaries: &[BenchmarkSummary]) -> String {
    summaries
        .iter()
        .map(|summary| serde_json::to_string(summary).unwrap_or_else(|error| panic!("{error}")))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn writer() -> Vec<BenchmarkSummary> {
    [
        ("preview_start", "passages_1000"),
        ("preview_start", "passages_10000"),
        ("cold_script", "effects_1000"),
        ("cold_script", "effects_10000"),
        ("changed_draft", "wide"),
        ("changed_draft", "dense"),
        ("accepted_draft", "wide"),
        ("accepted_draft", "dense"),
        ("completion_replacement", "wide"),
        ("completion_replacement", "dense"),
    ]
    .into_iter()
    .map(|(function, id)| summary(function, id))
    .collect()
}

/// The benchmark functions measured on every project fixture.
pub(super) const PROJECT_WORKFLOWS: [&str; 8] = [
    "compile",
    "encode",
    "decode",
    "next_line",
    "localised_next",
    "choose",
    "traverse",
    "preview_recovery",
];

/// A complete pull request comparison, its adapter case last.
pub(super) fn pr() -> Vec<BenchmarkSummary> {
    PROJECT_WORKFLOWS
        .into_iter()
        .flat_map(|function| ["small", "realistic"].map(|id| summary(function, id)))
        .chain([
            summary("scrollback_append", "scrollback_short"),
            summary("scrollback_append", "scrollback_long"),
            summary("scrollback_recent", "scrollback_short"),
            summary("scrollback_recent", "scrollback_long"),
            summary("adapter_choice", "sources_400"),
        ])
        .collect()
}
