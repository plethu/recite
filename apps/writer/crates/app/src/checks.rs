//! Findings that aren't mistakes in the scene: text its catalogues don't translate, and blocks
//! where players' saves fall back.
//!
//! Translations are checked as the open document changes. Save impact needs a whole build of the
//! saved project, so it runs once per save, and a newer save stops an older run.
use crate::Writer;
use crate::source_check::{self, SourceCheck};
use recite_core::Diagnostic;
use recite_writer_session::checks::{
    BuildControl, Configuration, ImpactAnalyzer, ImpactBatch, Interrupted, ProjectImpact,
    TranslationChecker, Trigger,
};
use recite_writer_session::messages;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

pub type Translations = SourceCheck<Configuration, Vec<Diagnostic>>;
pub type TranslationRequest = source_check::Request<Configuration>;
pub type TranslationsChecked = source_check::Checked<Configuration, Vec<Diagnostic>>;

impl TranslationRequest {
    /// Run on a worker; `checker` keeps the catalogues it has read.
    pub fn compare(self, checker: &mut TranslationChecker) -> TranslationsChecked {
        let findings = checker.check(&self.configuration, &self.key, &self.source);
        self.answered(findings)
    }
}

/// The saved files a save check covers.
#[derive(Clone, Debug, PartialEq)]
struct Saved {
    root: PathBuf,
    revision: u64,
}

#[derive(Default)]
pub struct SaveImpact {
    pub sender: Option<UnboundedSender<SaveImpactRequest>>,
    requested: Option<Saved>,
    running: Option<BuildControl>,
    found: Option<ProjectImpact>,
    /// Why saves could not be compared, such as a release that no longer exists.
    warnings: Vec<String>,
}

pub struct SaveImpactRequest {
    saved: Saved,
    control: BuildControl,
}

pub struct SaveImpactChecked {
    saved: Saved,
    result: Result<ImpactBatch, Interrupted>,
}

impl std::fmt::Debug for SaveImpactChecked {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SaveImpactChecked")
            .field("saved", &self.saved)
            .finish_non_exhaustive()
    }
}

impl SaveImpactRequest {
    /// Run on a worker; `analyzer` keeps the release's build between runs.
    pub fn execute(self, analyzer: &mut ImpactAnalyzer) -> SaveImpactChecked {
        let paths = [(self.saved.root.clone(), Trigger::Saved)];
        SaveImpactChecked {
            result: analyzer.run(&paths, &self.control),
            saved: self.saved,
        }
    }
}

impl Drop for SaveImpact {
    fn drop(&mut self) {
        self.stop();
    }
}

impl SaveImpact {
    fn stop(&mut self) {
        if let Some(control) = self.running.take() {
            control.cancel();
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindingKind {
    /// Players' saves would lose their place here.
    Saves,
    /// Some catalogue has no current translation of text here.
    Translation,
}

/// One finding about a beat of the open scene.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    pub beat: String,
    pub kind: FindingKind,
    pub text: String,
}

impl Writer {
    /// Start any check the last message made out of date. Frontends call this after every native
    /// message.
    pub fn check_project_if_needed(&mut self) {
        if self.session.checked_out() {
            return;
        }
        let files = self.session.project().map(|project| project.files());
        let checks = files.map(|files| files.checks());
        self.translations.request_if_needed(
            checks.filter(|checks| checks.is_translated()),
            self.session.model().document(),
        );
        let saved = files
            .filter(|files| files.checks().saves_baseline().is_some() && !files.saving)
            .map(|files| Saved {
                root: files.root().to_owned(),
                revision: files.saved_revision(),
            });
        let impact = &mut self.save_impact;
        let Some(saved) = saved else {
            // A save in progress keeps the last findings; a project with no release has none.
            if files.is_none_or(|files| files.checks().saves_baseline().is_none()) {
                impact.stop();
                impact.requested = None;
                impact.found = None;
                impact.warnings.clear();
            }
            return;
        };
        if impact.requested.as_ref() == Some(&saved) {
            return;
        }
        let Some(sender) = impact.sender.as_ref().filter(|sender| !sender.is_closed()) else {
            return;
        };
        let control = BuildControl::new();
        let request = SaveImpactRequest {
            saved: saved.clone(),
            control: control.clone(),
        };
        if sender.send(request).is_ok() {
            impact.stop();
            impact.requested = Some(saved);
            impact.running = Some(control);
        }
    }

    pub fn accept_translations(&mut self, checked: TranslationsChecked) {
        self.translations.accept(checked);
    }

    /// Keep a run's findings. One a newer save stopped has none, and that save asked again.
    pub fn accept_save_impact(&mut self, checked: SaveImpactChecked) {
        let impact = &mut self.save_impact;
        if impact.requested.as_ref() != Some(&checked.saved) {
            return;
        }
        impact.running = None;
        let Ok(batch) = checked.result else {
            return;
        };
        impact.warnings = batch.warnings;
        // The analyzer only lists a project whose findings changed.
        if let Some(project) = batch.projects.into_iter().next() {
            impact.found = Some(project);
        }
    }

    /// Check translations again although the text is unchanged, as after a catalogue is saved.
    pub(crate) fn recheck_translations(&mut self) {
        self.translations.forget_request();
    }

    /// Why players' saves could not be compared with the project's release.
    pub fn save_impact_warnings(&self) -> &[String] {
        &self.save_impact.warnings
    }

    /// Findings about the open scene's beats, in source order, saves before translations.
    pub fn findings(&self) -> Vec<Finding> {
        let document = self.session.model().document();
        let blocks = document.block_summaries();
        let position = |beat: &str| blocks.iter().position(|block| block.id().as_str() == beat);
        let key = document.key().as_str();
        let saves = self
            .save_impact
            .found
            .iter()
            .flat_map(|project| project.sources.values().flatten())
            .filter(|finding| finding.diagnostic.span.file == key)
            .map(|finding| {
                (
                    FindingKind::Saves,
                    finding.block.clone(),
                    &finding.diagnostic,
                )
            });
        let translations = self
            .translations
            .current(document)
            .into_iter()
            .flat_map(|checked| &checked.outcome)
            .filter_map(|diagnostic| {
                Some((
                    FindingKind::Translation,
                    self.beat_at(&diagnostic.span)?,
                    diagnostic,
                ))
            });
        let mut findings = saves
            .chain(translations)
            .filter_map(|(kind, beat, diagnostic)| {
                let text = messages::diagnostic(diagnostic);
                Some((position(&beat)?, Finding { beat, kind, text }))
            })
            .collect::<Vec<_>>();
        findings.sort_by_key(|(position, _)| *position);
        findings.into_iter().map(|(_, finding)| finding).collect()
    }
}

#[cfg(test)]
mod tests;
