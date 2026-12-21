//! Prose findings for the open document in projects with `[prose] enabled`.
//!
//! A project without `[prose]` captures no configuration, so nothing is sent and no checker is
//! built.
mod fixes;
mod problems;
use crate::Writer;
pub use crate::source_check::CheckGeneration;
use crate::source_check::{self, SourceCheck};
pub use problems::{Problem, Problems, ProseProblem};
pub use recite_writer_session::prose::{Checker, Configuration, Outcome};

pub type Prose = SourceCheck<Configuration, Outcome>;
pub type Request = source_check::Request<Configuration>;
pub type Checked = source_check::Checked<Configuration, Outcome>;

impl Request {
    /// Run on a worker; `checker` keeps per-project checkers and per-document findings.
    pub fn execute(self, checker: &mut Checker) -> Checked {
        let outcome = checker.check(&self.configuration, &self.key, &self.source);
        self.answered(outcome)
    }
}

impl Writer {
    /// Ask for the accepted source to be checked when it, or the project's prose settings,
    /// changed since the last request. Frontends call this after every native message.
    pub fn check_prose_if_needed(&mut self) {
        if self.session.checked_out() {
            return;
        }
        let configuration = self
            .session
            .project()
            .and_then(|project| project.files().prose());
        self.prose
            .request_if_needed(configuration, self.session.model().document());
    }

    /// Keep a worker's result when it answers the newest request.
    pub fn accept_prose(&mut self, checked: Checked) {
        self.prose.accept(checked);
    }

    /// The newest result, while the document still holds the source it checked.
    fn current_prose(&self) -> Option<&Checked> {
        self.prose.current(self.session.model().document())
    }

    /// Check again even though the source is unchanged, as after a dictionary edit.
    fn recheck_prose(&mut self) {
        self.prose.forget_request();
        self.check_prose_if_needed();
    }
}

#[cfg(test)]
mod tests;
