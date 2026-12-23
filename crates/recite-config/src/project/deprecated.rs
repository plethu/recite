//! Accessors that let a caller miss that files couldn't be read, kept until 0.4.0 removes them.

use super::{
    DiscoveredDocument, DiscoveredFile, DiscoveryDiagnostic, Incomplete, ProjectDiscoveryReport,
    ProjectManifest,
};

impl ProjectDiscoveryReport {
    /// The sources that could be read.
    #[deprecated(
        since = "0.3.2",
        note = "leaves out unreadable sources without saying so; use `files`. Removed in 0.4.0"
    )]
    #[must_use]
    pub fn documents(&self) -> &[DiscoveredDocument] {
        self.files()
            .unwrap_or_else(Incomplete::into_readable)
            .documents()
    }

    /// The catalogues that could be found.
    #[deprecated(
        since = "0.3.2",
        note = "leaves out unreadable folders without saying so; use `files`. Removed in 0.4.0"
    )]
    #[must_use]
    pub fn catalogs(&self) -> &[DiscoveredFile] {
        self.files()
            .unwrap_or_else(Incomplete::into_readable)
            .catalogs()
    }
}

impl ProjectManifest {
    /// The catalogues that could be found, and why any others couldn't.
    #[deprecated(since = "0.3.2", note = "use `find_catalogs`. Removed in 0.4.0")]
    #[must_use]
    pub fn discover_catalogs(&self) -> (Vec<DiscoveredFile>, Vec<DiscoveryDiagnostic>) {
        found_and_missed(self.find_catalogs())
    }

    /// The fixtures that could be found, and why any others couldn't.
    #[deprecated(since = "0.3.2", note = "use `find_fixtures`. Removed in 0.4.0")]
    #[must_use]
    pub fn discover_fixtures(&self) -> (Vec<DiscoveredFile>, Vec<DiscoveryDiagnostic>) {
        found_and_missed(self.find_fixtures())
    }
}

fn found_and_missed(
    found: Result<Vec<DiscoveredFile>, Incomplete<Vec<DiscoveredFile>>>,
) -> (Vec<DiscoveredFile>, Vec<DiscoveryDiagnostic>) {
    found.map_or_else(Incomplete::into_parts, |files| (files, Vec::new()))
}
