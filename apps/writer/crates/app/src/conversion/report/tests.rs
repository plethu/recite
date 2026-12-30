use super::*;
use crate::test_support;
use serde_json::{Value, json};

fn preview(result: &Value) -> Result<Review, String> {
    Review::read(
        serde_json::from_value(result.clone()).map_err(|_| incompatible())?,
        ResultStatus::Success,
        Direction::Export,
        Some(Format::Yarn),
    )
}

#[test]
fn an_export_needs_a_matching_target_and_a_valid_content_digest_before_approval() {
    let mut result = json!({
        "target":"yarn","outcome":"previewed","diagnostics":[],
        "source_root":{"encoding":"utf8","value":"src"},"write_command":"recite export",
        "suggested_output":{"encoding":"utf8","value":"out"},
        "report":{
            "format_version":1,"starts":[],"items":[],"files":[{"path":"dock.yarn","origins":[]}],"game_files":["Dock.cs"]
        }
    });
    assert!(preview(&result).is_err());
    for digest in ["a".repeat(63), "x".repeat(64)] {
        result["report"]["content_digest"] = digest.into();
        assert!(preview(&result).is_err());
    }
    result["report"]["content_digest"] = "ab".repeat(32).into();
    let review = preview(&result).unwrap();
    assert_eq!(review.files, ["dock.yarn", "Dock.cs"]);
    assert_eq!(review.outcome, Outcome::Exact);
    assert!(!review.written);
    result["target"] = "ink".into();
    assert!(preview(&result).is_err());
}

#[test]
fn validation_without_an_export_report_can_explain_but_never_approve_a_write() {
    let review = test_support::csv_review(Outcome::Invalid).unwrap();
    let Conversion::RefusedImport { report, .. } = review.data.as_ref() else {
        panic!("invalid import")
    };
    let result = json!({"diagnostics":[report.items[0].diagnostic]});
    let read = |format| {
        Review::read(
            serde_json::from_value(result.clone()).unwrap(),
            ResultStatus::ContentDiagnostics,
            Direction::Export,
            format,
        )
    };
    assert!(read(None).is_err());
    let invalid = read(Some(Format::Yarn)).unwrap();
    assert_eq!(invalid.format, Format::Yarn);
    assert_eq!(invalid.outcome, Outcome::Invalid);
    assert_eq!(invalid.findings[0].title, "Validation");
    assert!(invalid.approval().is_none());
}

#[test]
fn unsupported_actions_fail_closed_and_validation_keeps_its_own_location() {
    let report = test_support::csv_review(Outcome::Partial).unwrap();
    let mut result = serde_json::to_value(report.data.as_ref()).unwrap();
    let diagnostic = result["report"]["items"][0]["diagnostic"].clone();
    result["report"]["native_diagnostics"] = json!([diagnostic]);
    let review = Review::read(
        serde_json::from_value(result.clone()).unwrap(),
        ResultStatus::Success,
        Direction::Import,
        None,
    )
    .unwrap();
    assert_eq!(review.findings[0].title, "Changed");
    assert_eq!(review.findings[1].title, "Left out");
    assert_eq!(review.findings[2].title, "Validation");
    assert_eq!(review.findings[2].location, "dock.csv · line 2, column 1");
    result["report"]["items"][0]["action"] = "unrecognised".into();
    assert!(serde_json::from_value::<Conversion>(result).is_err());
}

#[test]
fn changing_only_a_restored_name_requires_fresh_approval() {
    let sample = test_support::csv_review(Outcome::Exact).unwrap();
    let mut data = serde_json::to_value(sample.data.as_ref()).unwrap();
    data["report"]["family"] = json!("json");
    let review = |name: &str| {
        let mut input = data.clone();
        input["report"]["project"]["original_names"] =
            json!({"from":"yarn","blocks":{"dock":name}});
        Review::read(
            serde_json::from_value(input).unwrap(),
            ResultStatus::Success,
            Direction::Import,
            Some(Format::Json),
        )
        .unwrap()
    };
    let first = review("Harbour");
    let changed = review("Pier");
    assert!(!super::super::same_report(&first.data, &changed.data));
}

#[test]
fn readiness_alone_invalidates_approval_and_legacy_previews_still_decode() {
    let legacy = test_support::csv_review(Outcome::Partial).unwrap();
    assert!(legacy.data.readiness().is_none());
    assert!(legacy.approval().is_some());
    let review = |readiness: Readiness, project: Value| {
        let mut data = serde_json::to_value(legacy.data.as_ref()).unwrap();
        data["readiness"] = json!(readiness);
        data["project"] = project;
        Review::read(
            serde_json::from_value(data).unwrap(),
            ResultStatus::Success,
            Direction::Import,
            Some(Format::Csv),
        )
        .unwrap()
    };
    let playable = review(Readiness::Playable, Value::Null);
    let repair = review(Readiness::NeedsRepair, Value::Null);
    let staged = review(
        Readiness::NeedsRepair,
        json!({"encoding":"utf8","value":"stage"}),
    );
    assert_eq!(playable.readiness(), Some(Readiness::Playable));
    assert_eq!(repair.readiness(), Some(Readiness::NeedsRepair));
    assert!(repair.approval().unwrap().partial);
    assert!(!super::super::same_report(&playable.data, &repair.data));
    assert!(!super::super::same_report(&playable.data, &staged.data));
    assert!(super::super::same_report(&repair.data, &staged.data));
}
