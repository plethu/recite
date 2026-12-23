use recite_core::Diagnostic;

use super::diagnostics::DiscoveryDiagnostic;

/// Project files found by a discovery that couldn't read all of them.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("some of the project's files couldn't be read")]
pub struct Incomplete<T> {
    readable: T,
    diagnostics: Vec<DiscoveryDiagnostic>,
}

impl<T> Incomplete<T> {
    pub(super) const fn new(readable: T, diagnostics: Vec<DiscoveryDiagnostic>) -> Self {
        Self {
            readable,
            diagnostics,
        }
    }

    /// The files that could be read. Conclusions drawn from them alone may be wrong for the
    /// project, so only tools that also report [`Self::diagnostics`] should use them.
    #[must_use]
    pub fn into_readable(self) -> T {
        self.readable
    }

    pub(super) fn into_parts(self) -> (T, Vec<DiscoveryDiagnostic>) {
        (self.readable, self.diagnostics)
    }

    #[must_use]
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics
            .iter()
            .map(DiscoveryDiagnostic::as_core_diagnostic)
            .collect()
    }
}
