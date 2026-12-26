use crate::support;

use serde_json::{Value, json};
use support::stdio::StdioHarness;

#[test]
fn consuming_client_pipelines_errors_and_continues_using_the_server() {
    let mut harness = StdioHarness::start(&json!({"capabilities": {}}));
    // StdioHarness reads stdout on its own thread throughout this input burst.
    let requests = (0..600)
        .map(|_| harness.request("recite/unsupported", &json!({})))
        .collect::<Vec<_>>();
    for id in requests {
        assert_eq!(harness.response_message(id)["error"]["code"], -32601);
    }
    harness.did_open("untitled:after-pipeline", 1, ":: start default\n-> END\n");
    harness.barrier("untitled:after-pipeline");
    harness.finish();
}

#[test]
fn consuming_client_pipelines_more_opens_than_the_update_capacity() {
    let mut harness = StdioHarness::start(&json!({"capabilities": {}}));
    // One analysis batch includes hundreds of lifecycle transitions in a debug
    // build. This is a delivery assertion, not a latency threshold.
    harness.set_read_timeout(std::time::Duration::from_secs(60));
    let uris: Vec<String> = (0..270)
        .map(|index| format!("untitled:pipeline-{index:03}"))
        .collect();
    for uri in &uris {
        harness.did_open(uri, 1, ":: start default\n-> END\n");
    }
    let messages = harness.barrier("untitled:pipeline-269");
    for uri in &uris {
        assert!(published(&messages, uri, 1), "{uri}");
    }

    harness.did_change("untitled:pipeline-000", 2, ":: changed default\n-> END\n");
    let messages = harness.barrier("untitled:pipeline-000");
    assert!(published(&messages, "untitled:pipeline-000", 2));
    harness.finish();
}

fn published(messages: &[Value], uri: &str, version: i32) -> bool {
    messages
        .iter()
        .any(|message| message["params"]["uri"] == uri && message["params"]["version"] == version)
}
