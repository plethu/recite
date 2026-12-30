use std::io::Cursor;

use gungraun_summary::either_or_both::EitherOrBoth;
use gungraun_summary::v7::{BenchmarkSummary, Metric, ToolMetricResults};
use recite_perf::{Scope, SourceRead, Uncompared, check_heap_peaks};

use super::support::{check_summaries, lines, pr, summary, writer};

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
    let named = Uncompared::default()
        .with_functions(new_function.as_bytes())
        .unwrap();
    check_summaries(Cursor::new(lines(&cases)), Scope::Writer, &named).unwrap();
    assert!(
        check_summaries(
            Cursor::new(lines(&cases)),
            Scope::Writer,
            &Uncompared::default()
        )
        .is_err()
    );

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
    let named = Uncompared::default()
        .with_functions("format_document".as_bytes())
        .unwrap();
    check_heap_peaks(Cursor::new(&input), &profiles, &named).unwrap();
    assert!(check_heap_peaks(Cursor::new(&input), &profiles, &Uncompared::default()).is_err());
}

#[test]
fn a_source_the_control_refused_excuses_only_the_cases_that_measure_it() {
    let read = |bench: &str, case: &str, refusal: Option<&str>| {
        serde_json::to_string(&SourceRead {
            bench: bench.to_owned(),
            case: case.to_owned(),
            source: case.to_owned(),
            refusal: refusal.map(str::to_owned),
        })
        .unwrap()
    };
    let check = |cases: &[BenchmarkSummary], reads: &[String]| {
        let uncompared = Uncompared::default()
            .with_refused_sources(reads.join("\n").as_bytes())
            .unwrap();
        check_summaries(Cursor::new(lines(cases)), Scope::Pr, &uncompared)
    };
    let refused = [
        read("workflows", "small", None),
        read("workflows", "realistic", Some("unknown syntax")),
    ];

    let mut cases = pr();
    for case in &mut cases {
        if case.id.as_deref() == Some("realistic") {
            *case = without_control(case.clone());
        }
    }
    check(&cases, &refused).unwrap();
    assert!(check(&cases, &refused[..1]).is_err());
    assert!(
        check(&cases, &[read("bound_text", "realistic", Some("other"))]).is_err(),
        "another target's case of the same name"
    );

    let small = cases
        .iter()
        .position(|case| case.id.as_deref() == Some("small"))
        .unwrap();
    cases[small] = without_control(cases[small].clone());
    assert!(check(&cases, &refused).is_err());
}
