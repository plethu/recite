//! Independently owned external application processes.
use std::path::PathBuf;

const LAUNCHER_STOPPED: &str = "The external application launcher stopped unexpectedly.";

/// A launched external application. Its own thread reaps the process, so dropping the handoff
/// never abandons it.
pub struct Handoff {
    exit: async_channel::Receiver<Result<(), String>>,
}
impl Handoff {
    pub fn configured(
        path: PathBuf,
        editor: Option<&crate::startup::EditorCommand>,
    ) -> Result<Self, String> {
        match editor {
            Some(editor) => {
                let mut command = std::process::Command::new(&editor.program);
                command.args(&editor.args).arg(path);
                Self::command(command)
            }
            None => Self::start(path),
        }
    }
    pub fn start(path: PathBuf) -> Result<Self, String> {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer.exe"
        } else {
            "xdg-open"
        };
        let mut command = std::process::Command::new(program);
        command.arg(path);
        Self::command(command)
    }
    pub fn command(mut command: std::process::Command) -> Result<Self, String> {
        let (send, exit) = async_channel::bounded(1);
        std::thread::Builder::new().name("recite-external-editor".into()).spawn(move || {
            let status = command.status().map_err(|e| e.to_string()).and_then(|status| {
                if status.success() { Ok(()) } else { Err(format!("The external editor exited with {status}. Check the configured editor command.")) }
            });
            let _ = send.send_blocking(status);
        }).map_err(|e| e.to_string())?;
        Ok(Self { exit })
    }
    /// Waits for the application to exit.
    pub async fn exited(self) -> Result<(), String> {
        self.exit
            .recv()
            .await
            .unwrap_or_else(|_| Err(LAUNCHER_STOPPED.into()))
    }
    /// Blocks the calling thread until the application exits; in async code, await
    /// [`Self::exited`] instead.
    pub fn wait(self) -> Result<(), String> {
        self.exit
            .recv_blocking()
            .unwrap_or_else(|_| Err(LAUNCHER_STOPPED.into()))
    }
}

#[cfg(test)]
mod tests;
