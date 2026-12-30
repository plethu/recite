//! Continue a running conversation using its rebuilt asset while the game runs from the Godot editor.

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use godot::builtin::Callable;
use godot::classes::node::{InternalMode, ProcessMode};
use godot::classes::{Os, ProjectSettings, Timer};
use godot::prelude::*;
use recite_adapter::ReloadOutcome;
use recite_adapter::resume_names::fallback_reason_name;
use recite_core::LineId;
use recite_runtime::DialogueEvent;

use crate::adapter::{ReciteDialogueAsset, ReciteOutput};
use crate::bindings::ReciteDialogueNode;
use crate::dialogue_resource::ReciteDialogueResource;

const CHECK_SECONDS: f64 = 0.25;

/// The compiled file a conversation plays, and what the player is looking at.
pub(crate) struct LiveReload {
    resource: Gd<ReciteDialogueResource>,
    source: GString,
    file: PathBuf,
    seen: Option<FileStamp>,
    shown: Vec<LineId>,
}

/// Godot reports modified times in whole seconds, which misses quick edits.
#[derive(Eq, PartialEq)]
struct FileStamp {
    modified: SystemTime,
    length: u64,
}

impl FileStamp {
    fn read(file: &PathBuf) -> Option<Self> {
        let metadata = fs::metadata(file).ok()?;
        Some(Self {
            modified: metadata.modified().ok()?,
            length: metadata.len(),
        })
    }
}

impl LiveReload {
    /// `None` in an exported game, or when `resource` came from no compiled file.
    fn new(resource: Gd<ReciteDialogueResource>) -> Option<Self> {
        if !Os::singleton().has_feature("editor") {
            return None;
        }
        let source = resource.bind().compiled_file()?;
        let file = PathBuf::from(
            ProjectSettings::singleton()
                .globalize_path(&source)
                .to_string(),
        );
        Some(Self {
            // The file may be newer than what was loaded, so the first check reads it.
            seen: None,
            resource,
            source,
            file,
            shown: Vec::new(),
        })
    }

    pub(crate) fn follow(&mut self, outputs: &[ReciteOutput]) {
        let mut lines = outputs
            .iter()
            .filter_map(|output| match output {
                DialogueEvent::Line(line) => Some(line.id.clone()),
                _ => None,
            })
            .peekable();
        if lines.peek().is_some() {
            self.shown = lines.collect();
        }
    }

    /// The rebuilt file's bytes, once for each time it changes.
    fn rebuilt(&mut self) -> Option<Vec<u8>> {
        let stamp = FileStamp::read(&self.file)?;
        if self.seen.as_ref() == Some(&stamp) {
            return None;
        }
        let bytes = fs::read(&self.file).ok()?;
        self.seen = Some(stamp);
        Some(bytes)
    }
}

impl ReciteDialogueNode {
    pub(crate) fn watch_for_rebuilds(&mut self, resource: Gd<ReciteDialogueResource>) {
        self.live = LiveReload::new(resource);
        if self.live.is_none() || self.live_timer.is_some() {
            return;
        }
        // Godot blocks add_child while existing children get ready. The parent can be
        // freed before the deferred call, so allocate the timer only when it can be attached.
        let id = self.base().instance_id();
        Callable::from_fn("recite_attach_reload_timer", move |_| {
            if let Ok(mut node) = Gd::<Self>::try_from_instance_id(id) {
                node.bind_mut().attach_reload_timer();
            }
        })
        .call_deferred(&[]);
    }

    fn attach_reload_timer(&mut self) {
        if self.live_timer.is_some() || self.live.is_none() {
            return;
        }
        let mut timer = Timer::new_alloc();
        timer.set_wait_time(CHECK_SECONDS);
        timer.set_autostart(true);
        // Games often pause themselves while dialogue plays.
        timer.set_process_mode(ProcessMode::ALWAYS);
        timer.set_ignore_time_scale(true);
        timer
            .signals()
            .timeout()
            .connect_other(self, Self::check_for_rebuild);
        self.base_mut()
            .add_child_ex(&timer)
            .internal(InternalMode::BACK)
            .done();
        self.live_timer = Some(timer);
    }

    fn check_for_rebuild(&mut self) {
        if !self.driver.has_active_session() {
            return;
        }
        let Some(live) = &mut self.live else {
            return;
        };
        let Some(bytes) = live.rebuilt() else {
            return;
        };
        let asset = match ReciteDialogueAsset::load_from_bytes(&bytes) {
            Ok(asset) => asset,
            Err(error) => {
                godot_warn!("Recite couldn't load {}: {error}", live.file.display());
                return;
            }
        };
        if self.driver.active_asset_id() != Some(asset.asset_id()) {
            return;
        }
        // The next conversation started from this resource plays the new version too.
        let mut resource = live.resource.bind_mut();
        if resource.compiled_file().as_ref() == Some(&live.source) {
            resource.adopt(&bytes, asset.clone());
        }
        drop(resource);
        self.handlers.check_again(asset.asset_id());
        self.report_unhandled_calls(&asset);
        let shown = self.live.as_ref().map_or(&[][..], |live| &live.shown);
        match self.driver.reload(&asset, shown) {
            Ok(ReloadOutcome::Reloaded { output, .. }) => self.emit_reloaded(&output),
            Ok(ReloadOutcome::Fallback(fallback)) => godot_warn!(
                "Recite kept the running dialogue on its old version ({}). Start it again to play the new one.",
                fallback_reason_name(&fallback.reason)
            ),
            Ok(_) => {}
            Err(error) => {
                self.emit_error_result(error);
            }
        }
    }
}
