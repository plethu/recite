//! Findings that aren't mistakes in the scene: text its catalogues don't translate, and blocks
//! where players' saves fall back.
//!
//! Translations are checked as the open document changes. Save impact needs a whole build of the
//! saved project, so it runs once per save, and a newer save stops an older run.
mod wording;
use crate::Writer;
use crate::source_check::{self, SourceCheck};
use recite_core::Diagnostic;
use recite_writer_session::checks::{
    BuildControl, Configuration, ImpactAnalyzer, Interrupted, ProjectImpact, TranslationChecker,
    Trigger,
};
use recite_writer_session::messages;
use recite_writer_session::project::SavedRevision;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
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
    baseline: String,
    revision: SavedRevision,
}

#[derive(Default)]
pub struct SaveImpact {
    pub sender: Option<UnboundedSender<SaveImpactRequest>>,
    requested: Option<Saved>,
    running: Option<BuildControl>,
    found: Option<ProjectImpact>,
    /// What saves lose that no beat can be marked for: removed beats, and a comparison that could
    /// not be made, as when the release no longer exists.
    notices: Vec<String>,
}

pub struct SaveImpactRequest {
    saved: Saved,
    control: BuildControl,
}

struct Compared {
    found: Option<ProjectImpact>,
    warnings: Vec<String>,
}

pub struct SaveImpactChecked {
    saved: Saved,
    result: Result<Compared, Interrupted>,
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
        let root = &self.saved.root;
        let result = analyzer
            .run(&[(root.clone(), Trigger::Saved)], &self.control)
            .map(|batch| Compared {
                // The batch leaves out unchanged findings, which a project opened again needs.
                found: analyzer.findings(root).cloned(),
                warnings: batch.warnings,
            });
        SaveImpactChecked {
            result,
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

/// The open scene's findings, kept because every view of a beat asks for them.
#[derive(Default)]
pub struct Findings {
    key: String,
    source: Option<Arc<str>>,
    translations: Vec<Finding>,
    listed: Vec<Finding>,
    beats: BTreeSet<String>,
}

impl Writer {
    /// Start any check the last message made out of date. Frontends call this after every native
    /// message.
    pub fn check_project_if_needed(&mut self) {
        if self.session.checked_out() {
            return;
        }
        let checked = (
            self.translations.is_idle(),
            self.save_impact.found.is_some(),
        );
        self.request_project_checks();
        let document = self.session.model().document();
        let listed = self.findings.source.as_deref();
        if !listed.is_some_and(|source| std::ptr::eq(source, document.source()))
            || self.findings.key != document.key().as_str()
            || checked
                != (
                    self.translations.is_idle(),
                    self.save_impact.found.is_some(),
                )
        {
            self.list_findings();
        }
    }

    fn request_project_checks(&mut self) {
        let files = self.session.project().map(|project| project.files());
        let checks = files.map(|files| files.checks());
        self.translations.request_if_needed(
            checks.filter(|checks| checks.is_translated()),
            self.session.model().document(),
        );
        let baseline = checks.and_then(|checks| checks.saves_baseline());
        let impact = &mut self.save_impact;
        let Some((files, baseline)) = files.zip(baseline) else {
            impact.stop();
            impact.requested = None;
            impact.found = None;
            impact.notices.clear();
            return;
        };
        if files.saving {
            return;
        }
        let saved = Saved {
            root: files.root().to_owned(),
            baseline: baseline.to_owned(),
            revision: files.saved_revision(),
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
        self.list_findings();
    }

    /// Keep a run's findings. One a newer save stopped has none, and that save asked again.
    pub fn accept_save_impact(&mut self, checked: SaveImpactChecked) {
        let impact = &mut self.save_impact;
        if impact.requested.as_ref() != Some(&checked.saved) {
            return;
        }
        impact.running = None;
        if let Ok(compared) = checked.result {
            let removed = compared
                .found
                .iter()
                .filter_map(|project| project.manifest.as_ref())
                .flat_map(|manifest| &manifest.diagnostics)
                .map(|removed| match wording::block(removed) {
                    Some(beat) => wording::saves(beat, &checked.saved.baseline, removed),
                    None => messages::diagnostic(removed),
                });
            impact.notices = compared.warnings.into_iter().chain(removed).collect();
            impact.found = compared.found;
            self.list_findings();
        }
    }

    /// Check translations again although the text is unchanged, as after a catalogue is saved.
    pub(crate) fn recheck_translations(&mut self) {
        self.translations.forget_request();
    }

    /// Removed beats whose saves fall back, and why saves could not be compared, if they couldn't.
    pub fn save_impact_notices(&self) -> &[String] {
        &self.save_impact.notices
    }

    /// The release whose saves the project is compared with, if it names one.
    pub fn saves_baseline(&self) -> Option<&str> {
        self.session.project()?.files().checks().saves_baseline()
    }

    /// Findings about the open scene's beats, in source order, saves before translations.
    pub fn findings(&self) -> &[Finding] {
        &self.findings.listed
    }

    pub fn has_finding(&self, beat: &str) -> bool {
        self.findings.beats.contains(beat)
    }

    pub fn beats_with_findings(&self) -> usize {
        self.findings.beats.len()
    }

    /// The beat each translation finding is in, while the source it was checked against is open.
    fn translation_findings(&self) -> Option<Vec<Finding>> {
        let document = self.session.model().document();
        let checked = self.translations.current(document)?;
        let headers = document
            .block_summaries()
            .iter()
            .map(|block| (block.span().start.line(), block.id()))
            .collect::<BTreeMap<_, _>>();
        let mut findings = Vec::with_capacity(checked.outcome.len());
        for diagnostic in &checked.outcome {
            if let Some(beat) = headers.get(&diagnostic.span.start.line()) {
                findings.push(Finding {
                    beat: beat.to_string(),
                    kind: FindingKind::Translation,
                    text: wording::translation(beat.as_str(), diagnostic),
                });
            }
        }
        Some(findings)
    }

    /// List the findings for the open scene as it now reads.
    fn list_findings(&mut self) {
        let document = self.session.model().document();
        let key = document.key().as_str();
        let translations = if self.translations.is_idle() {
            Vec::new()
        } else if let Some(current) = self.translation_findings() {
            current
        } else if self.findings.key == key {
            // Until the edited text is checked, its beats keep the marks they had.
            std::mem::take(&mut self.findings.translations)
        } else {
            Vec::new()
        };
        let release = self.saves_baseline().unwrap_or_default();
        let document = self.session.model().document();
        let saves = self
            .save_impact
            .found
            .iter()
            .flat_map(|project| project.sources.values().flatten())
            .filter(|finding| finding.diagnostic.span.file == key)
            .map(|finding| Finding {
                beat: finding.block.clone(),
                kind: FindingKind::Saves,
                text: wording::saves(&finding.block, release, &finding.diagnostic),
            });
        let blocks = document.block_summaries();
        let positions = blocks
            .iter()
            .enumerate()
            .map(|(position, block)| (block.id().as_str(), position))
            .collect::<BTreeMap<_, _>>();
        let mut listed = saves
            .chain(translations.iter().cloned())
            .filter_map(|finding| Some((*positions.get(finding.beat.as_str())?, finding)))
            .collect::<Vec<_>>();
        listed.sort_by_key(|(position, _)| *position);
        // Several save points in a beat can be lost for one reason.
        listed.dedup();
        let listed = listed
            .into_iter()
            .map(|(_, finding)| finding)
            .collect::<Vec<_>>();
        self.findings = Findings {
            key: key.to_owned(),
            source: Some(document.source_snapshot()),
            beats: listed.iter().map(|finding| finding.beat.clone()).collect(),
            translations,
            listed,
        };
    }
}

#[cfg(test)]
mod tests;
