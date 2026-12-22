//! What every scene's report adds up to.

use std::collections::{BTreeMap, BTreeSet};

use recite_compiler::authoring::{
    CoverageReport, CoverageState, CoverageUnit, DialoguePaths, SceneFinding, ScenePaths,
    UnmetReason,
};
use recite_core::{Diagnostic, SourceSpan};

/// Why no fixture visited a required unit. Later variants say more about how to visit it.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Unmet {
    NotInDialogue,
    Unreachable,
    NoRun,
    EnteredBy(Vec<String>),
}

pub(super) struct Overall {
    required: Vec<CoverageUnit>,
    wanted: BTreeSet<CoverageUnit>,
    unmet: BTreeMap<CoverageUnit, Unmet>,
    visited: BTreeSet<CoverageUnit>,
    reached: BTreeSet<CoverageUnit>,
    blocks: BTreeMap<CoverageUnit, SourceSpan>,
    findings: Vec<SceneFinding>,
}

impl Overall {
    pub(super) fn new(required: Vec<CoverageUnit>) -> Self {
        Self {
            wanted: required.iter().cloned().collect(),
            unmet: required
                .iter()
                .map(|unit| (unit.clone(), Unmet::NotInDialogue))
                .collect(),
            required,
            visited: BTreeSet::new(),
            reached: BTreeSet::new(),
            blocks: BTreeMap::new(),
            findings: Vec::new(),
        }
    }

    pub(super) fn add_dialogue(&mut self, paths: &DialoguePaths<'_>) {
        for (block, location) in paths.blocks() {
            if !self.blocks.contains_key(block) {
                self.blocks.insert(block.clone(), location.clone());
            }
        }
        for (unit, unmet) in &mut self.unmet {
            if paths.contains(unit) {
                unmet.raise(Unmet::Unreachable);
            }
        }
    }

    pub(super) fn add_scene(
        &mut self,
        paths: &ScenePaths<'_, '_>,
        report: &CoverageReport,
        findings: Vec<SceneFinding>,
    ) {
        let visited = report
            .items()
            .iter()
            .filter(|item| item.state == CoverageState::Visited)
            .map(|item| &item.unit);
        add(&mut self.visited, visited);
        add(&mut self.reached, paths.reached());
        self.findings.extend(findings);

        let here = report
            .items()
            .iter()
            .filter(|item| self.wanted.contains(&item.unit))
            .map(|item| item.unit.clone())
            .collect::<Vec<_>>();
        for requirement in report.unmet(&here) {
            let UnmetReason::NotVisited {
                entered_block_by, ..
            } = requirement.reason
            else {
                continue;
            };
            let reason = if !paths.reaches(&requirement.unit) {
                Unmet::Unreachable
            } else if entered_block_by.is_empty() {
                Unmet::NoRun
            } else {
                let fixtures = &report.identity().fixtures;
                Unmet::EnteredBy(
                    entered_block_by
                        .iter()
                        .map(|index| fixtures[*index].path.clone())
                        .collect(),
                )
            };
            if let Some(unmet) = self.unmet.get_mut(&requirement.unit) {
                unmet.raise(reason);
            }
        }
    }

    /// The required units no scene's fixtures visited, in the order they were required.
    pub(super) fn unmet(&self) -> Vec<(&CoverageUnit, &Unmet)> {
        self.required
            .iter()
            .filter(|unit| !self.visited.contains(unit))
            .filter_map(|unit| Some((unit, self.unmet.get(unit)?)))
            .collect()
    }

    /// The blocks no scene can enter, in source order.
    pub(super) fn unentered(&self) -> Vec<(&CoverageUnit, &SourceSpan)> {
        let mut blocks = self
            .blocks
            .iter()
            .filter(|(block, _)| !self.reached.contains(block) && !self.visited.contains(block))
            .collect::<Vec<_>>();
        blocks.sort_by_key(|(_, location)| {
            let start = location.start;
            (location.file.as_str(), start.line(), start.column())
        });
        blocks
    }

    /// Each finding once, without what one scene rules out and another reaches.
    pub(super) fn findings(&self) -> Vec<Diagnostic> {
        let mut seen = BTreeSet::new();
        self.findings
            .iter()
            .filter(|finding| {
                finding
                    .unit
                    .as_ref()
                    .is_none_or(|unit| !self.reached.contains(unit) && !self.visited.contains(unit))
            })
            .map(|finding| &finding.diagnostic)
            .filter(|diagnostic| {
                let start = diagnostic.span.start;
                seen.insert((
                    diagnostic.code.to_string(),
                    diagnostic.span.file.clone(),
                    start.line(),
                    start.column(),
                    diagnostic.message.clone(),
                ))
            })
            .cloned()
            .collect()
    }
}

impl Unmet {
    fn raise(&mut self, reason: Self) {
        match (&mut *self, reason) {
            (Self::EnteredBy(known), Self::EnteredBy(more)) => {
                for fixture in more {
                    if !known.contains(&fixture) {
                        known.push(fixture);
                    }
                }
            }
            (known, reason) if reason > *known => *known = reason,
            _ => {}
        }
    }
}

fn add<'a>(units: &mut BTreeSet<CoverageUnit>, more: impl Iterator<Item = &'a CoverageUnit>) {
    for unit in more {
        if !units.contains(unit) {
            units.insert(unit.clone());
        }
    }
}
