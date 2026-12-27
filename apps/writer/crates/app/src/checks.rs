//! Save impact builds the whole saved project, so it runs once per save, not per edit.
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
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

pub type Translations = SourceCheck<Configuration, Vec<Diagnostic>>;
pub type TranslationRequest = source_check::Request<Configuration>;
pub type TranslationsChecked = source_check::Checked<Configuration, Vec<Diagnostic>>;

impl TranslationRequest {
    pub fn compare(self, checker: &mut TranslationChecker) -> TranslationsChecked {
        let findings = checker.check(&self.configuration, &self.key, &self.source);
        self.answered(findings)
    }
}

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
    Saves,
    Translation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    pub beat: String,
    pub kind: FindingKind,
    pub text: String,
}

#[derive(Default)]
pub struct Findings {
    key: String,
    source: Option<Arc<str>>,
    translations: Vec<Finding>,
    listed: Vec<Finding>,
    beats: BTreeSet<String>,
}

impl Writer {
    /// Frontends call this after every native message.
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

    pub(crate) fn recheck_translations(&mut self) {
        self.translations.forget_request();
    }

    pub fn save_impact_notices(&self) -> &[String] {
        &self.save_impact.notices
    }

    /// Warnings about the project's manifest and schema.
    pub fn project_warnings(&self) -> impl ExactSizeIterator<Item = String> {
        let files = self.session.project().map(|project| project.files());
        let warnings = files.map_or(&[][..], |files| files.warnings());
        warnings.iter().map(move |warning| {
            let root = files.map_or(Path::new(""), |files| files.root());
            wording::project(root, warning)
        })
    }

    pub fn saves_baseline(&self) -> Option<&str> {
        self.session.project()?.files().checks().saves_baseline()
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings.listed
    }

    pub fn has_finding(&self, beat: &str) -> bool {
        self.findings.beats.contains(beat)
    }

    pub fn beats_with_findings(&self) -> usize {
        self.findings.beats.len()
    }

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

    fn list_findings(&mut self) {
        let document = self.session.model().document();
        let key = document.key().as_str();
        let translations = if self.translations.is_idle() {
            Vec::new()
        } else if let Some(current) = self.translation_findings() {
            current
        } else if self.findings.key == key {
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
        // The build groups lost save points by line, which the wording leaves out.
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
