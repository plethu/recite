//! Coverage checks around the upstream Gungraun measurement/report owner.
mod decode_heap;
mod heap_peak;
mod required_workloads;
mod uncompared;
pub use decode_heap::DecodeAssetSizes;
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
    decode_assets: &DecodeAssetSizes,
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
        let blocks = check_metrics(&summary, pairing).map_err(|error| format!("{key}: {error}"))?;
        if summary.function_name == "decode" {
            decode_assets
                .check(id, blocks)
                .map_err(|error| format!("{key}: {error}"))?;
        }
    }
    let expected = required_workloads::expected(scope);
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
) -> Result<u64, Box<dyn std::error::Error>> {
    let mut instructions = false;
    let mut heap = None;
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
                if heap.is_some() {
                    return Err("duplicate heap profile".into());
                }
                for metric in [DhatMetric::TotalBytes, DhatMetric::AtTGmaxBytes] {
                    paired(
                        &metrics.0.get(&metric).ok_or("heap counter missing")?.values,
                        pairing,
                    )?;
                }
                let (blocks, _) = paired(
                    &metrics
                        .0
                        .get(&DhatMetric::TotalBlocks)
                        .ok_or("heap block counter missing")?
                        .values,
                    pairing,
                )?;
                heap = Some(blocks);
            }
            _ => return Err("unexpected profiling tool".into()),
        }
    }
    match heap {
        Some(blocks) if instructions => Ok(blocks),
        _ => Err("instruction or heap profile missing".into()),
    }
}
