//! Deterministic project fixtures and worker drivers for Writer tests.
//!
//! Native callbacks schedule owned work; these helpers execute it synchronously so tests in this
//! crate and the frontend observe the same ordering without a toolkit.
pub use crate::Writer;
use crate::navigation::worker::Job as NavigationJob;
use recite_writer_session::ProjectSession;
use recite_writer_session::project::save::sequence;
use std::fs;
use tokio::sync::mpsc as async_mpsc;

const MANIFEST: &str = "format_version = 1\n[project]\ncontent_set = \"test\"\nversion = \"1\"\n";

pub fn project(source: &str) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    fs::write(directory.path().join("recite.project.toml"), MANIFEST)?;
    fs::write(directory.path().join("scene.recite"), source)?;
    Ok(directory)
}

/// A one-scene project whose manifest names `schema` as its `schema.json`.
pub fn schema_project(
    schema: &str,
    source: &str,
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let directory = project(source)?;
    fs::write(
        directory.path().join("recite.project.toml"),
        format!("{MANIFEST}schema = \"schema.json\"\n"),
    )?;
    fs::write(directory.path().join("schema.json"), schema)?;
    Ok(directory)
}

pub fn open(directory: &tempfile::TempDir) -> Result<Writer, Box<dyn std::error::Error>> {
    let session =
        ProjectSession::open(directory.path(), Some(std::path::Path::new("scene.recite")))?;
    Ok(Writer::from_session(
        crate::session::Session::Project(Box::new(session)),
        None,
    ))
}

pub fn finish_navigation(
    writer: &mut Writer,
    requests: &mut async_mpsc::UnboundedReceiver<NavigationJob>,
) -> Result<(), Box<dyn std::error::Error>> {
    while writer.navigation.busy() {
        let completed = requests.try_recv()?.execute();
        let request = completed.request.clone();
        if let Some(retired) = writer.accept_navigation(completed) {
            retired.retire()?;
        }
        writer.navigation_retired(&request);
    }
    Ok(())
}

pub fn finish_work(
    writer: &mut Writer,
    requests: &mut async_mpsc::UnboundedReceiver<sequence::Work>,
) -> Result<(), Box<dyn std::error::Error>> {
    while writer.work.busy() {
        let work = requests.try_recv()?;
        writer.accept_save_work(work.execute());
    }
    Ok(())
}

pub fn save(writer: &mut Writer) -> Result<(), Box<dyn std::error::Error>> {
    let (sender, mut requests) = async_mpsc::unbounded_channel();
    writer.work.sender = Some(sender);
    writer.save();
    finish_work(writer, &mut requests)
}

impl crate::shell::Shell {
    /// A shell already showing `writer`, as after a completed project opening.
    pub fn with_writer(writer: Writer) -> Self {
        Self {
            writer: Some(writer),
            show_welcome: false,
            status: String::new(),
            ..Self::empty()
        }
    }
}

/// Put a Writer into `phase` directly, as a frontend test scenario setup.
pub fn set_phase(writer: &mut Writer, phase: crate::Phase) {
    writer.phase = phase;
}
/// Put document actions into `menu` directly, as a frontend test scenario setup.
pub fn set_document_menu(writer: &mut Writer, menu: crate::attention::DocumentMenu) {
    writer.document_menu = menu;
}
/// Show or hide the project welcome overlay directly, as a frontend test scenario setup.
pub fn set_welcome(shell: &mut crate::shell::Shell, shown: bool) {
    shell.show_welcome = shown;
}
/// Show or hide settings directly, as a frontend test scenario setup.
pub fn set_settings(shell: &mut crate::shell::Shell, shown: bool) {
    shell.set_settings_open(shown);
}

/// The same mapped source before a repair, after a partial repair and ready to publish.
pub fn csv_review(
    outcome: crate::conversion::Outcome,
) -> Result<crate::conversion::Review, String> {
    use crate::conversion::{Direction, Format, Outcome, Review};
    use recite_protocol::ResultStatus;
    use serde_json::json;
    let status = match outcome {
        Outcome::Invalid => "invalid",
        Outcome::Partial => "partial",
        Outcome::Exact => "complete",
    };
    let finding = |row: u32, action: &str, detail: &str| {
        json!({
            "action": action, "construct":"row",
            "provenance": {"file":"dock.csv","record_key":row.to_string(),"location":{"kind":"csv","row":row,"column":2,"header":"speaker"}},
            "diagnostic": {
                "version":1,"code":"RECITE_IMPORT003","severity":"warning",
                "span":{"file":"dock.csv","start":{"line":row,"column":1},"end":{"line":row,"column":2}},
                "presentation":{"id":"diagnostic-import-003","arguments":{"detail":{"type":"string","value":detail}}},
                "compatibility_message":detail,"related":[],"help":null,"explanation":null
            },
            "follow_up":"Check the speaker column."
        })
    };
    let items = match outcome {
        Outcome::Invalid => vec![finding(2, "rejected", "A required field is missing.")],
        Outcome::Partial => vec![
            finding(2, "converted_with_loss", "The speaker name changed."),
            finding(4, "skipped", "The row has no dialogue."),
        ],
        Outcome::Exact => Vec::new(),
    };
    let mut result = json!({
        "report":{
            "family":"csv","format_version":2,"status":status,"items":items,
            "files":[{"file":"dock.csv","path":"src/dock.recite","source":"","mappings":[]}],
            "speakers":[],"native_diagnostics":[],
            "project":{"language":"en","scenes":[],"catalogs":[{"language":"fr","contents":""}]}
        }
    });
    let status = if outcome == Outcome::Invalid {
        ResultStatus::ContentDiagnostics
    } else {
        result["project"] = json!(null);
        ResultStatus::Success
    };
    Review::read(
        serde_json::from_value(result).map_err(|error| error.to_string())?,
        status,
        Direction::Import,
        Some(Format::Csv),
    )
}
