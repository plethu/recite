use std::collections::BTreeSet;
use std::io::Cursor;

use gungraun_summary::either_or_both::EitherOrBoth;
use gungraun_summary::v7::{BenchmarkSummary, Metric, ToolMetricResults};
use recite_perf::{Scope, check_heap_peaks, check_summaries};

use super::support::{lines, summary, writer};

/// `summary` as Gungraun reports a workload whose requested control was never saved.
fn without_control(mut summary: BenchmarkSummary) -> BenchmarkSummary {
    summary.baselines.1 = None;
    for profile in &mut summary.profiles.0 {
        let candidate_only = |values: &mut EitherOrBoth<Metric>| {
            if let EitherOrBoth::Both(new, _) = values {
                *values = EitherOrBoth::Left(*new);
            }
        };
        match &mut profile.data.total.metrics {
            ToolMetricResults::Callgrind(metrics) => {
                metrics
                    .0
                    .values_mut()
                    .for_each(|m| candidate_only(&mut m.values));
            }
            ToolMetricResults::Dhat(metrics) => {
                metrics
                    .0
                    .values_mut()
                    .for_each(|m| candidate_only(&mut m.values));
            }
            _ => {}
        }
    }
    summary
}

#[test]
fn a_case_the_control_cannot_run_needs_only_the_candidates_counters() {
    let mut cases = writer();
    let new_function = cases[0].function_name.clone();
    cases[0] = without_control(cases[0].clone());
    let named = BTreeSet::from([new_function.clone()]);
    check_summaries(Cursor::new(lines(&cases)), Scope::Writer, &named).unwrap();
    assert!(check_summaries(Cursor::new(lines(&cases)), Scope::Writer, &BTreeSet::new()).is_err());

    // Naming a case excuses neither its absence nor another case's missing control.
    let mut absent = cases.clone();
    absent.retain(|summary| summary.function_name != new_function);
    assert!(check_summaries(Cursor::new(lines(&absent)), Scope::Writer, &named).is_err());
    let other = cases
        .iter()
        .position(|summary| summary.function_name != new_function)
        .unwrap();
    cases[other] = without_control(cases[other].clone());
    assert!(check_summaries(Cursor::new(lines(&cases)), Scope::Writer, &named).is_err());
}

#[test]
fn a_case_the_control_cannot_run_has_no_peak_heap_to_compare() {
    let directory = tempfile::tempdir().unwrap();
    let summary = without_control(summary("format_document", "beats_100"));
    let input = lines(&[summary]);
    let profiles = directory.path().join("profiles");
    let named = BTreeSet::from(["format_document".to_owned()]);
    check_heap_peaks(Cursor::new(&input), &profiles, &named).unwrap();
    assert!(check_heap_peaks(Cursor::new(&input), &profiles, &BTreeSet::new()).is_err());
}
