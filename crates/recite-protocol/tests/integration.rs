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
