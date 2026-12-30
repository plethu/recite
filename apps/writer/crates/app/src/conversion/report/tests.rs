use super::*;
use crate::test_support;
use serde_json::json;

#[test]
fn an_export_needs_a_matching_target_and_a_valid_content_digest_before_approval() {
    let mut result = json!({
        "status":"success",
        "data":{"target":"yarn","outcome":"previewed","report":{
            "format_version":1, "items":[], "files":["dock.yarn"], "game_files":[{"path":"Dock.cs"}]
        }}
    });
    let preview =
        |result: &Value| Review::read(result.clone(), Direction::Export, Some(Format::Yarn));
    assert!(preview(&result).is_err());
    for digest in ["a".repeat(63), "x".repeat(64)] {
        result["data"]["report"]["content_digest"] = digest.into();
        assert!(preview(&result).is_err());
    }
    result["data"]["report"]["content_digest"] = "ab".repeat(32).into();
    let review = preview(&result).unwrap();
    assert_eq!(review.files, ["dock.yarn", "Dock.cs"]);
    assert_eq!(review.outcome, Outcome::Exact);
    assert!(!review.written);
    result["data"]["target"] = "ink".into();
    assert!(preview(&result).is_err());
}

#[test]
fn validation_without_an_export_report_can_explain_but_never_approve_a_write() {
    let review = test_support::csv_review(Outcome::Invalid).unwrap();
    let diagnostic = &review.data["report"]["items"][0]["diagnostic"];
    let result = json!({
        "status":"content_diagnostics",
        "data":{"report":null, "diagnostics":[diagnostic]}
    });
    assert!(Review::read(result.clone(), Direction::Export, None).is_err());
    let invalid = Review::read(result, Direction::Export, Some(Format::Yarn)).unwrap();
    assert_eq!(invalid.format, Format::Yarn);
    assert_eq!(invalid.outcome, Outcome::Invalid);
    assert_eq!(invalid.findings[0].title, "Validation");
    assert!(invalid.approval().is_none());
}

#[test]
fn unsupported_actions_fail_closed_and_validation_keeps_its_own_location() {
    let report = test_support::csv_review(Outcome::Partial).unwrap();
    let mut result = json!({"status":"success", "data":report.data.as_ref()});
    let diagnostic = result["data"]["report"]["items"][0]["diagnostic"].clone();
    result["data"]["report"]["native_diagnostics"] = json!([diagnostic]);
    let review = Review::read(result.clone(), Direction::Import, None).unwrap();
    assert_eq!(review.findings[0].title, "Changed");
    assert_eq!(review.findings[1].title, "Left out");
    assert_eq!(review.findings[2].title, "Validation");
    assert_eq!(review.findings[2].location, "dock.csv · line 2, column 1");
    result["data"]["report"]["items"][0]["action"] = "unrecognised".into();
    assert!(Review::read(result, Direction::Import, None).is_err());
}
