#![cfg(test)]
//! What the commands say about calls that name their arguments, or should.

use std::fs;

use crate::support;
use support::*;

#[test]
fn a_call_that_relies_on_argument_order_warns_without_failing() {
    let (_temp, root) = v1_pack();
    let scene = root.join("src/arrival.recite");
    let source = fs::read_to_string(&scene).expect("read scene");
    let named = "trust_at_least(actor_a=operator, actor_b=lacuna, threshold=2)";
    assert!(source.contains(named));
    fs::write(
        &scene,
        source.replace(named, "trust_at_least(operator, lacuna, 2)"),
    )
    .expect("write scene");

    let warned = run(recite().current_dir(&root).arg("validate"));
    assert!(warned.status.success());
    warned.assert_stderr_contains("warning[RECITE_VALIDATE060]");

    let compiled = run(recite().current_dir(&root).arg("compile"));
    compiled.assert_success();
    compiled.assert_stderr_contains("warning[RECITE_VALIDATE060]");

    for command in [
        &["validate"][..],
        &["compile", "src", "--output", "arrival.recitec"],
    ] {
        let structured = run(recite()
            .current_dir(&root)
            .args(command)
            .args(["--format", "structured"]));
        structured.assert_success().assert_stderr("");
        let records = records(&structured);
        let result = records.last().expect("result record");
        assert_eq!(result["status"], "success", "{result}");
        assert!(
            result.to_string().contains("RECITE_VALIDATE060"),
            "{command:?}: {result}"
        );
    }

    let upgraded = run(recite().current_dir(&root).args(["project", "upgrade"]));
    assert!(upgraded.status.success());
    upgraded.assert_stderr_contains("named the arguments of 1 condition or effect");
    assert_eq!(fs::read_to_string(&scene).expect("read scene"), source);
}

#[test]
fn a_schema_that_was_not_loaded_is_not_reported_as_missing() {
    let (_temp, root) = v1_pack();
    fs::write(root.join("src/unreadable.recite"), [0xff, 0xfe]).expect("write source");
    for command in [&["project", "validate"][..], &["compile"]] {
        let output = run(recite().current_dir(&root).args(command));
        output.assert_failure();
        output.assert_stderr_not_contains("RECITE_VALIDATE059");
    }

    fs::write(
        root.join("src/unreadable.recite"),
        ":: broken\n:if ready(\n-> END\n",
    )
    .expect("write source");
    let refused = run(recite()
        .current_dir(&root)
        .args(["block", "rename", "broken", "mended"]));
    refused.assert_failure();
    refused.assert_stderr_contains("RECITE_PARSE");
    refused.assert_stderr_not_contains("RECITE_VALIDATE059");
}
