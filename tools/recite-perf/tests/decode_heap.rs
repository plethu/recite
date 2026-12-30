use gungraun_summary::either_or_both::EitherOrBoth;
use gungraun_summary::v7::{BenchmarkSummary, DhatMetric, Metric, ToolMetricResults};
use recite_perf::{DecodeAssetSizes, Scope, Uncompared, check_summaries};

use super::support::{PROJECT_WORKFLOWS, lines, pr, summary};

const ASSETS: &[u8] = br#"[
    {"fixture": "small", "asset_bytes": 1024},
    {"fixture": "realistic:v1-pack", "asset_bytes": 2048},
    {"fixture": "medium", "asset_bytes": 4096}
]"#;

fn set_blocks(case: &mut BenchmarkSummary, values: EitherOrBoth<Metric>) {
    let ToolMetricResults::Dhat(metrics) = &mut case.profiles.0[1].data.total.metrics else {
        panic!("test profile must be DHAT");
    };
    metrics.0.get_mut(&DhatMetric::TotalBlocks).unwrap().values = values;
}

#[test]
fn applies_the_ceiling_to_candidate_blocks_for_each_encoded_fixture() {
    let assets = DecodeAssetSizes::read(ASSETS).unwrap();
    let mut cases = pr();
    cases.extend(PROJECT_WORKFLOWS.map(|function| summary(function, "medium")));
    let check = |cases: &[_]| {
        check_summaries(
            lines(cases).as_bytes(),
            Scope::Full,
            &Uncompared::default(),
            &assets,
        )
    };
    for (id, limit) in [("small", 57), ("realistic", 114), ("medium", 228)] {
        let index = cases
            .iter()
            .position(|case| case.function_name == "decode" && case.id.as_deref() == Some(id))
            .unwrap();
        let paired = |blocks| EitherOrBoth::Both(Metric::Int(blocks), Metric::Int(500));
        set_blocks(&mut cases[index], paired(limit));
        check(&cases).unwrap();
        set_blocks(&mut cases[index], paired(limit + 1));
        let error = check(&cases).unwrap_err().to_string();
        assert!(error.contains(&format!("decode/{id}:")), "{error}");
        assert!(error.contains("57 blocks/KiB ceiling"), "{error}");
        set_blocks(&mut cases[index], paired(limit));
    }
}

#[test]
fn enforces_fractional_kib_for_a_decode_without_a_control() {
    let assets = DecodeAssetSizes::read(
        &br#"[
            {"fixture": "small", "asset_bytes": 1023},
            {"fixture": "realistic:v1-pack", "asset_bytes": 2048}
        ]"#[..],
    )
    .unwrap();
    let uncompared = Uncompared::default()
        .with_refused_sources(
            &br#"{"bench":"workflows","case":"small","source":"small","refusal":"unsupported"}"#[..],
        )
        .unwrap();
    let mut cases = pr();
    let index = cases
        .iter()
        .position(|case| case.function_name == "decode" && case.id.as_deref() == Some("small"))
        .unwrap();
    cases[index].baselines.1 = None;
    let check =
        |cases: &[_]| check_summaries(lines(cases).as_bytes(), Scope::Pr, &uncompared, &assets);
    set_blocks(&mut cases[index], EitherOrBoth::Left(Metric::Int(56)));
    check(&cases).unwrap();
    set_blocks(&mut cases[index], EitherOrBoth::Left(Metric::Int(57)));
    let error = check(&cases).unwrap_err().to_string();
    assert!(
        error.contains("57 scoped DHAT blocks for 1023 encoded bytes"),
        "{error}"
    );
}

#[test]
fn requires_positive_unambiguous_encoded_lengths() {
    let assets =
        DecodeAssetSizes::read(&br#"[{"fixture":"small","asset_bytes":1024}]"#[..]).unwrap();
    let error = check_summaries(
        lines(&pr()).as_bytes(),
        Scope::Pr,
        &Uncompared::default(),
        &assets,
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("encoded asset length missing for realistic:v1-pack"),
        "{error}"
    );

    for report in [
        r#"[{"fixture":"small","asset_bytes":0}]"#,
        r#"[{"fixture":"small","asset_bytes":1024},{"fixture":"small","asset_bytes":2048}]"#,
    ] {
        assert!(DecodeAssetSizes::read(report.as_bytes()).is_err());
    }
}
