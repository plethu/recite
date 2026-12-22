//! What a scene's paths prove, as diagnostics that show their reasoning.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use recite_core::compiled::BlockIndex;
use recite_core::diagnostic_contracts::{arguments, project};
use recite_core::{Diagnostic, DiagnosticSeverity, SourceSpan};

use super::super::inventory::Place;
use super::super::{CoverageReport, CoverageState};
use super::{SceneFinding, ScenePaths};

impl ScenePaths<'_, '_> {
    /// What the scene can never do, in source order. A branch or choice that a run in `report`
    /// did take is left out: its fixture has the game change its mind between two events.
    #[must_use]
    pub fn findings(&self, report: &CoverageReport) -> Vec<SceneFinding> {
        let visited = report
            .items()
            .iter()
            .filter(|item| item.state == CoverageState::Visited)
            .map(|item| &item.unit)
            .collect::<BTreeSet<_>>();
        let mut findings = self
            .walked
            .blocked
            .keys()
            .filter_map(|place| self.whole.item(*place))
            .filter(|item| !visited.contains(&item.unit))
            .filter_map(|item| {
                Some(SceneFinding {
                    unit: Some(item.unit.clone()),
                    diagnostic: self.blocked(item.place, &item.location)?,
                })
            })
            .chain(
                self.endless()
                    .chain(self.silent_loops())
                    .map(|diagnostic| SceneFinding {
                        unit: None,
                        diagnostic,
                    }),
            )
            .collect::<Vec<_>>();
        findings.sort_by(|left, right| source_order(&left.diagnostic.span, &right.diagnostic.span));
        findings
    }

    fn blocked(&self, place: Place, location: &SourceSpan) -> Option<Diagnostic> {
        let conflict = self.walked.blocked.get(&place)?;
        let condition = self.whole.conditions.text(place)?;
        if let Place::Choice(choice) = place {
            let choice_id = self.whole.dialogue.choices[choice.as_u32() as usize]
                .id
                .as_str();
            return Some(project::CHOICE_NEVER_AVAILABLE.diagnostic(
                DiagnosticSeverity::Warning,
                format!("choice `{choice_id}` is never available: `{condition}` can't be true"),
                location.clone(),
                arguments::ChoiceIdCondition {
                    choice_id: choice_id.to_owned(),
                    condition,
                },
            ));
        }
        let finding = project::BRANCH_NEVER_RUNS.diagnostic(
            DiagnosticSeverity::Warning,
            format!("this branch never runs: `{condition}` can't be true here"),
            location.clone(),
            arguments::Condition { condition },
        );
        let finding = finding.with_related_presentations(conflict.iter().filter_map(|other| {
            let condition = self.whole.conditions.text(*other)?;
            Some(
                project::BRANCH_NEVER_RUNS_RELATED
                    .related(self.location(*other)?, arguments::Condition { condition }),
            )
        }));
        Some(match self.whole.conditions.exhausted(place) {
            Some(function) => finding.with_help_presentation(
                project::BRANCH_NEVER_RUNS_SCHEMA.presentation(arguments::Function {
                    function: function.to_owned(),
                }),
            ),
            None => finding,
        })
    }

    /// The blocks that lead only to one another, where play is known to enter them.
    fn endless(&self) -> impl Iterator<Item = Diagnostic> {
        let exits = &self.walked.exits;
        let mut into = BTreeMap::<_, Vec<_>>::new();
        for (block, next) in exits {
            into.entry(*next).or_default().push(*block);
        }
        let mut ending = BTreeSet::new();
        let mut pending = into.remove(&None).unwrap_or_default();
        while let Some(block) = pending.pop() {
            if ending.insert(block) {
                pending.extend(into.remove(&Some(block)).unwrap_or_default());
            }
        }
        let entered = exits
            .iter()
            .filter(|(block, _)| ending.contains(block))
            .filter_map(|(_, next)| *next)
            .chain([self.entry])
            .filter(|block| !ending.contains(block) && self.walked.entered.contains(block))
            .collect::<BTreeSet<_>>();
        entered.into_iter().map(|block| {
            let (block_id, location) = self.block(block);
            project::SCENE_CANNOT_END.diagnostic(
                DiagnosticSeverity::Warning,
                format!("the scene can't end once it enters block `{block_id}`"),
                location,
                arguments::BlockId { block_id },
            )
        })
    }

    fn silent_loops(&self) -> impl Iterator<Item = Diagnostic> {
        let mut reported = BTreeSet::new();
        self.walked.loops.iter().filter_map(move |found| {
            let mut blocks = BTreeSet::from([found.block]);
            blocks.extend(found.places.iter().filter_map(|place| match place {
                Place::Block(block) => Some(*block),
                _ => None,
            }));
            // Each block on the way round finds the same loop.
            if !reported.insert(blocks) {
                return None;
            }
            let (block_id, location) = self.block(found.block);
            let finding = project::SILENT_LOOP.diagnostic(
                DiagnosticSeverity::Warning,
                format!("block `{block_id}` can repeat without pausing for the game"),
                location,
                arguments::BlockId { block_id },
            );
            let holding = found.places.iter().filter_map(|place| {
                let condition = self.whole.conditions.text(*place)?;
                Some(
                    project::SILENT_LOOP_RELATED
                        .related(self.location(*place)?, arguments::Condition { condition }),
                )
            });
            Some(finding.with_related_presentations(holding))
        })
    }

    fn block(&self, block: BlockIndex) -> (String, SourceSpan) {
        let row = &self.whole.dialogue.blocks[block.as_u32() as usize];
        let location = &self.whole.dialogue.source_maps[row.source_map.as_u32() as usize].span;
        (row.id.as_str().to_owned(), location.clone())
    }

    fn location(&self, place: Place) -> Option<SourceSpan> {
        self.whole.item(place).map(|item| item.location.clone())
    }
}

fn source_order(left: &SourceSpan, right: &SourceSpan) -> Ordering {
    let position = |span: &SourceSpan| (span.start.line(), span.start.column());
    (left.file.as_str(), position(left)).cmp(&(right.file.as_str(), position(right)))
}
