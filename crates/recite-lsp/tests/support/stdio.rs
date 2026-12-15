use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use url::Url;

const READ_TIMEOUT: Duration = Duration::from_secs(2);
// The initialize response also covers process start, which coverage instrumentation and parallel
// test binaries can slow well past the per-message limit.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
// An instrumented process writes its coverage data as it exits, which a busy disk slows as much.
const EXIT_TIMEOUT: Duration = Duration::from_secs(30);
const EXIT_POLL: Duration = Duration::from_millis(5);

pub(crate) struct StdioHarness {
    child: Child,
    stdin: ChildStdin,
    messages: Receiver<io::Result<Value>>,
    pending: VecDeque<Value>,
    initialize: Value,
    next_id: u64,
    read_timeout: Duration,
}

#[allow(
    dead_code,
    reason = "the stdio harness owns helpers used by different protocol integration binaries"
)]
impl StdioHarness {
    pub(crate) fn start(params: &Value) -> Self {
        let mut harness = Self::start_uninitialized(params);
        harness.assert_no_messages();
        harness.send_initialized();
        harness
    }

    pub(crate) fn start_uninitialized(params: &Value) -> Self {
        Self::start_uninitialized_with_env(params, &[])
    }

    pub(crate) fn start_uninitialized_with_env(
        params: &Value,
        environment: &[(&str, &std::ffi::OsStr)],
    ) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_recite-lsp"))
            .env_clear()
            // Keep instrumented server execution in the caller's coverage report.
            .envs(std::env::var_os("LLVM_PROFILE_FILE").map(|value| ("LLVM_PROFILE_FILE", value)))
            .envs(environment.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|error| panic!("spawn recite-lsp binary: {error}"));
        let stdin = child
            .stdin
            .take()
            .unwrap_or_else(|| panic!("binary stdin is not piped"));
        let stdout = child
            .stdout
            .take()
            .unwrap_or_else(|| panic!("binary stdout is not piped"));
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                match read_message(&mut reader) {
                    Ok(message) => {
                        if sender.send(Ok(message)).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(Err(error));
                        break;
                    }
                }
            }
        });
        let mut harness = Self {
            child,
            stdin,
            messages,
            pending: VecDeque::new(),
            initialize: Value::Null,
            next_id: 1,
            read_timeout: STARTUP_TIMEOUT,
        };
        let initialize_id = harness.request("initialize", params);
        harness.initialize = harness.expect_response(initialize_id);
        harness.read_timeout = READ_TIMEOUT;
        harness
    }

    pub(crate) fn set_read_timeout(&mut self, timeout: Duration) {
        self.read_timeout = timeout;
    }

    pub(crate) fn initialize(&self) -> &Value {
        &self.initialize
    }

    pub(crate) fn send_initialized(&mut self) {
        self.notify("initialized", &json!({}));
    }

    pub(crate) fn assert_no_messages(&self) {
        if let Some(message) = self.pending.front() {
            panic!("unexpected pending message before initialized: {message}");
        }
        match self.messages.recv_timeout(Duration::from_millis(50)) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Ok(Ok(message)) => panic!("unexpected message before initialized: {message}"),
            Ok(Err(error)) => panic!("stdio message is invalid JSON-RPC: {error}"),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                panic!("stdio message stream disconnected before initialized")
            }
        }
    }

    pub(crate) fn request(&mut self, method: &str, params: &Value) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    pub(crate) fn request_result(&mut self, method: &str, params: &Value) -> Value {
        let id = self.request(method, params);
        self.expect_response(id)
    }

    pub(crate) fn notify(&mut self, method: &str, params: &Value) {
        self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    pub(crate) fn did_open(&mut self, uri: &str, version: i32, text: &str) {
        self.notify(
            "textDocument/didOpen",
            &json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": "recite",
                    "version": version,
                    "text": text
                }
            }),
        );
    }

    pub(crate) fn did_change(&mut self, uri: &str, version: i32, text: &str) {
        self.notify(
            "textDocument/didChange",
            &json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": text }]
            }),
        );
    }

    pub(crate) fn diagnostics(&mut self, uri: &str) -> Value {
        self.next_message_matching(|message| {
            message.get("method") == Some(&json!("textDocument/publishDiagnostics"))
                && message["params"]["uri"] == uri
        })["params"]
            .clone()
    }

    pub(crate) fn assert_no_message(&self) {
        if let Some(message) = self.pending.front() {
            panic!("unexpected pending stale-result message: {message}");
        }
        match self.messages.recv_timeout(Duration::from_millis(150)) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Ok(message) => panic!("unexpected stale-result message: {message:?}"),
            Err(error) => panic!("stdio reader failed while checking silence: {error}"),
        }
    }

    pub(crate) fn assert_no_stale_publication(&self, uri: &str) {
        if let Some(message) = self.pending.iter().find(|message| {
            message.get("method") == Some(&json!("textDocument/publishDiagnostics"))
                && message["params"]["uri"] == uri
        }) {
            panic!("unexpected stale diagnostic publication: {message}");
        }
    }

    fn send(&mut self, message: &Value) {
        let body = serde_json::to_vec(&message)
            .unwrap_or_else(|error| panic!("JSON-RPC message is serializable: {error}"));
        write!(self.stdin, "Content-Length: {}\r\n\r\n", body.len())
            .unwrap_or_else(|error| panic!("write headers: {error}"));
        self.stdin
            .write_all(&body)
            .unwrap_or_else(|error| panic!("write JSON-RPC message: {error}"));
        self.stdin
            .flush()
            .unwrap_or_else(|error| panic!("flush JSON-RPC message: {error}"));
    }

    pub(crate) fn response_message(&mut self, id: u64) -> Value {
        self.next_message_matching(|message| message.get("id") == Some(&json!(id)))
    }

    fn expect_response(&mut self, id: u64) -> Value {
        let message = self.next_message_matching(|message| message.get("id") == Some(&json!(id)));
        assert!(
            message.get("error").is_none(),
            "unexpected response: {message}"
        );
        message
            .get("result")
            .cloned()
            .unwrap_or_else(|| panic!("response {id} omitted result"))
    }

    pub(crate) fn receive_message(&mut self) -> Value {
        self.pending.pop_front().unwrap_or_else(|| self.receive())
    }

    pub(crate) fn barrier(&mut self, uri: &str) -> Vec<Value> {
        let request_id = self.request(
            "textDocument/completion",
            &json!({
                "textDocument": { "uri": uri },
                "position": { "line": 0, "character": 0 }
            }),
        );
        let mut messages: Vec<Value> = self.pending.drain(..).collect();
        loop {
            let message = self.receive();
            if message.get("id") == Some(&json!(request_id)) {
                assert!(
                    message.get("error").is_none(),
                    "barrier request failed: {message}"
                );
                return messages;
            }
            messages.push(message);
        }
    }

    fn receive(&self) -> Value {
        self.messages
            .recv_timeout(self.read_timeout)
            .unwrap_or_else(|error| panic!("stdio message within timeout: {error}"))
            .unwrap_or_else(|error| panic!("stdio message is valid JSON-RPC: {error}"))
    }

    fn next_message_matching(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        if let Some(index) = self.pending.iter().position(&predicate) {
            return self
                .pending
                .remove(index)
                .unwrap_or_else(|| panic!("matching pending stdio message disappeared"));
        }
        loop {
            let message = self.receive();
            if predicate(&message) {
                return message;
            }
            self.pending.push_back(message);
        }
    }

    pub(crate) fn finish(mut self) {
        let shutdown_id = self.request("shutdown", &Value::Null);
        let _ = self.expect_response(shutdown_id);
        self.notify("exit", &Value::Null);
        let mut exited = false;
        for _ in 0..EXIT_TIMEOUT.as_millis() / EXIT_POLL.as_millis() {
            match self
                .child
                .try_wait()
                .unwrap_or_else(|error| panic!("poll recite-lsp exit: {error}"))
            {
                Some(status) => {
                    assert!(
                        status.success(),
                        "recite-lsp exited unsuccessfully: {status}"
                    );
                    exited = true;
                    break;
                }
                None => thread::sleep(EXIT_POLL),
            }
        }
        assert!(exited, "recite-lsp did not exit within timeout");
    }
}

impl Drop for StdioHarness {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[allow(
    dead_code,
    reason = "the stdio harness owns URI conversion used by different protocol integration binaries"
)]
pub(crate) fn file_uri(path: &Path) -> String {
    Url::from_file_path(path)
        .unwrap_or_else(|()| {
            panic!(
                "path cannot be represented as a file URI: {}",
                path.display()
            )
        })
        .to_string()
}

fn read_message(reader: &mut impl BufRead) -> io::Result<Value> {
    let mut content_length = None;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.is_empty() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "stdio closed"));
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            content_length = Some(value.trim().parse::<usize>().map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid content length: {error}"),
                )
            })?);
        }
    }
    let length = content_length.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length header")
    })?;
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
