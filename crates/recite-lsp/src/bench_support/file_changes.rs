//! Kept out of `driver.rs`, which comparisons copy onto older revisions that can't do this.
use lsp_types::Uri;

use super::LspBenchmarkDriver;

impl LspBenchmarkDriver {
    /// Applies one notification that the files at `uris` changed on disk.
    pub fn watched_files_changed(&mut self, uris: &[Uri]) {
        self.workspace.refresh_files(uris);
    }

    /// How many times the project has been read since the workspace opened.
    #[must_use]
    pub fn project_rereads(&self) -> usize {
        self.workspace.project_rereads()
    }
}
