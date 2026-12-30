use recite_protocol::{
    ErrorCategory, ErrorCode, ErrorOperation, Response, ResultStatus, StructuredCommand,
    StructuredError, StructuredInvocation,
};
use serde_json::{Value, json};

fn import() -> StructuredInvocation {
    StructuredInvocation {
        command: StructuredCommand::Import,
        invocation_id: Some("one".into()),
    }
}

fn decode(input: &str, exit: Option<i32>) -> Option<Response<Vec<u8>>> {
    import().decode(input.as_bytes(), exit).ok()
}

#[test]
fn a_result_carries_its_status_and_typed_payload() {
    for status in [ResultStatus::Success, ResultStatus::ContentDiagnostics] {
        let start = serde_json::to_string(&import().started()).unwrap();
        let end = serde_json::to_string(&import().result(status, [1, 2])).unwrap();
        let response = decode(
            &format!("{start}\n{end}\n"),
            Some(status.exit_code().into()),
        );
        assert!(
            matches!(response, Some(Response::Result{status:actual, data}) if status == actual && data == [1,2])
        );
    }
}

#[test]
fn an_operational_failure_is_distinct_from_a_result_with_diagnostics() {
    let error = StructuredError {
        category: ErrorCategory::Io,
        code: ErrorCode::Read,
        operation: ErrorOperation::Read,
        path: None,
        related_path: None,
        details: Some(json!({"extra": "detail"})),
    };
    let start = serde_json::to_string(&import().started()).unwrap();
    let end = serde_json::to_string(&import().error(error)).unwrap();
    let input = format!("{start}\n{end}");
    assert!(
        matches!(decode(&input, Some(1)),Some(Response::Error(error)) if error.code == ErrorCode::Read)
    );
    assert!(decode(&input, Some(0)).is_none());
}

#[test]
fn validation_checks_both_records_and_the_actual_process_exit() {
    let start = json!({"version":1,"event":"command.started","sequence":0,"command":"import","invocation_id":"one"});
    let end = json!({"version":1,"event":"command.result","sequence":1,"command":"import","invocation_id":"one","status":"success","exit_code":0,"data":[1]});
    let accepted =
        |start: &Value, end: &Value, code| decode(&format!("{start}\n{end}"), code).is_some();
    assert!(accepted(&start, &end, Some(0)));
    assert!(!accepted(&start, &end, None));
    assert!(!accepted(&start, &end, Some(1)));
    for (key, value) in [
        ("command", json!("export")),
        ("command", json!("unknown")),
        ("version", json!(2)),
        ("sequence", json!(4)),
        ("invocation_id", json!("two")),
        ("event", json!("command.unknown")),
    ] {
        let mut wrong = start.clone();
        wrong[key] = value.clone();
        assert!(!accepted(&wrong, &end, Some(0)));
        wrong = end.clone();
        wrong[key] = value;
        assert!(!accepted(&start, &wrong, Some(0)));
    }
    let mut wrong = end.clone();
    wrong["exit_code"] = json!(1);
    assert!(!accepted(&start, &wrong, Some(1)));
    wrong = end.clone();
    wrong["status"] = json!("content_diagnostics");
    assert!(!accepted(&start, &wrong, Some(0)));
    wrong = end.clone();
    wrong["data"] = json!("not a list");
    assert!(!accepted(&start, &wrong, Some(0)));
    for input in [
        format!("{start}"),
        format!("{end}\n{start}"),
        format!("{start}\n{end}\n{end}"),
    ] {
        assert!(decode(&input, Some(0)).is_none());
    }
}

#[test]
fn error_codes_in_messages_match_the_protocol() {
    use strum::IntoEnumIterator;
    for code in ErrorCode::iter() {
        assert_eq!(json!(code), code.to_string());
    }
}

#[test]
fn an_import_preview_and_a_refusal_have_distinct_project_fields() {
    use recite_protocol::conversion::Conversion;
    let mut payload = json!({
        "project":null,
        "report":{"family":"csv","status":"partial","format_version":2,"files":[],
            "speakers":[],"items":[],"native_diagnostics":[]}
    });
    let check = |payload: &Value, command, status| {
        let data: Conversion = serde_json::from_value(payload.clone()).unwrap();
        data.validate(command, status).is_ok()
    };
    let success = ResultStatus::Success;
    let diagnostics = ResultStatus::ContentDiagnostics;
    let command = StructuredCommand::Import;
    assert!(check(&payload, command, success));
    assert!(!check(&payload, StructuredCommand::Export, success));
    assert!(!check(&payload, command, diagnostics));
    payload.as_object_mut().unwrap().remove("project");
    assert!(check(&payload, command, diagnostics));
    assert!(!check(&payload, command, success));
    payload["report"]["status"] = "complete".into();
    assert!(!check(&payload, command, diagnostics));
    payload["report"]["status"] = "invalid".into();
    assert!(check(&payload, command, diagnostics));
    payload["report"]["format_version"] = 3.into();
    assert!(!check(&payload, command, diagnostics));
}

#[test]
fn malformed_export_reports_cannot_fall_back_to_diagnostics_only() {
    use recite_protocol::conversion::Conversion;
    let mut payload = json!({
        "target":"twee","source_root":{"encoding":"utf8","value":"story"},"diagnostics":[],
        "report":{"format_version":1,"content_digest":"aa".repeat(32),"items":[],"files":[],"starts":[],"game_files":[]},
        "outcome":"written","project":{"encoding":"utf8","value":"new"}
    });
    let valid = |payload: &Value, status| {
        serde_json::from_value::<Conversion>(payload.clone())
            .is_ok_and(|data| data.validate(StructuredCommand::Export, status).is_ok())
    };
    assert!(valid(&payload, ResultStatus::Success));
    assert!(!valid(&payload, ResultStatus::ContentDiagnostics));
    payload["report"]["content_digest"] = "gg".repeat(32).into();
    assert!(!valid(&payload, ResultStatus::Success));
    payload["report"]["items"] = json!([{"issue":"unknown"}]);
    assert!(serde_json::from_value::<Conversion>(payload).is_err());
    assert!(valid(
        &json!({"diagnostics":[]}),
        ResultStatus::ContentDiagnostics
    ));
}

#[test]
fn a_report_cannot_silently_discard_an_unfamiliar_loss_before_approval() {
    use recite_protocol::conversion::Conversion;

    let import = json!({
        "report":{"family":"ink","status":"complete","format_version":2,
            "files":[{"file":"story.ink","path":"src/story.recite","source":"","mappings":[]}],
            "speakers":[],"items":[],"native_diagnostics":[]},
        "project":null
    });
    let export = json!({
        "target":"ink","source_root":{"encoding":"utf8","value":"story"},"diagnostics":[],
        "report":{"format_version":1,"content_digest":"ab".repeat(32),"items":[],
            "files":[{"path":"story.ink","origins":[]}],"starts":[],"game_files":[]},
        "outcome":"written","project":{"encoding":"utf8","value":"new"}
    });
    for original in [import, export] {
        assert!(serde_json::from_value::<Conversion>(original.clone()).is_ok());
        let mut changed = original.clone();
        changed["report"]["unexpected_loss"] = true.into();
        assert!(serde_json::from_value::<Conversion>(changed).is_err());
        let mut changed = original;
        changed["report"]["files"][0]["unexpected_loss"] = true.into();
        assert!(serde_json::from_value::<Conversion>(changed).is_err());
    }
}
