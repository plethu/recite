//! Every coverage unit a compiled dialogue declares, in block and statement order.

use std::collections::BTreeSet;

use recite_core::SourceSpan;
use recite_core::compiled::{
    BlockIndex, BranchArm, ChoiceIndex, CompiledDialogue, CompiledMatchPattern,
    CompiledStatementKind, LineIndex, MatchArmIndex, SourceMapIndex, StatementIndex,
    StatementRange,
};

use super::{ArmKey, CoverageUnit};

/// A unit together with where it lives, before any run is observed.
pub(super) struct InventoryItem {
    pub(super) unit: CoverageUnit,
    pub(super) block: BlockIndex,
    pub(super) location: SourceSpan,
    pub(super) place: Place,
}

/// A unit's compiled address, which play passes through.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Place {
    Block(BlockIndex),
    Statement(StatementIndex),
    Choice(ChoiceIndex),
    Arm(StatementIndex, BranchArm),
}

pub(super) fn inventory(dialogue: &CompiledDialogue) -> Vec<InventoryItem> {
    let mut walk = Walk::new(dialogue, Units::All);
    walk.run();
    walk.items
}

/// The compiled address of every branch arm, in the order [`inventory`] lists them.
pub(super) fn arms(dialogue: &CompiledDialogue) -> Vec<(StatementIndex, BranchArm)> {
    let mut walk = Walk::new(dialogue, Units::Arms);
    walk.run();
    walk.arms
}

#[derive(Clone, Copy)]
enum Units {
    All,
    /// Only where each branch arm is, without building any unit.
    Arms,
}

struct Walk<'a> {
    dialogue: &'a CompiledDialogue,
    units: Units,
    seen: BTreeSet<StatementIndex>,
    items: Vec<InventoryItem>,
    arms: Vec<(StatementIndex, BranchArm)>,
    block: BlockIndex,
}

impl<'a> Walk<'a> {
    fn new(dialogue: &'a CompiledDialogue, units: Units) -> Self {
        Self {
            dialogue,
            units,
            seen: BTreeSet::new(),
            items: Vec::new(),
            arms: Vec::new(),
            block: BlockIndex::new(0),
        }
    }

    fn run(&mut self) {
        let dialogue = self.dialogue;
        for (index, block) in (0..).zip(&dialogue.blocks) {
            self.block = BlockIndex::new(index);
            self.push(
                |_| CoverageUnit::Block(block.id.clone()),
                block.source_map,
                Place::Block(self.block),
            );
        }
        for (index, block) in (0..).zip(&dialogue.blocks) {
            self.block = BlockIndex::new(index);
            self.range(block.statements);
        }
    }

    fn push(
        &mut self,
        unit: impl FnOnce(&Self) -> CoverageUnit,
        source_map: SourceMapIndex,
        place: Place,
    ) {
        match self.units {
            Units::Arms => {
                if let Place::Arm(statement, arm) = place {
                    self.arms.push((statement, arm));
                }
            }
            Units::All => {
                let item = InventoryItem {
                    unit: unit(self),
                    block: self.block,
                    location: self.span(source_map).clone(),
                    place,
                };
                self.items.push(item);
            }
        }
    }

    fn span(&self, source_map: SourceMapIndex) -> &SourceSpan {
        &self.dialogue.source_maps[source_map.as_u32() as usize].span
    }

    fn range(&mut self, range: StatementRange) {
        let start = range.start.as_u32();
        for index in (start..start + range.len).map(StatementIndex::new) {
            if self.seen.insert(index) {
                self.statement(index);
            }
        }
    }

    fn statement(&mut self, index: StatementIndex) {
        let dialogue = self.dialogue;
        let statement = &dialogue.statements[index.as_u32() as usize];
        match &statement.kind {
            CompiledStatementKind::Line(line) => self.line(*line, index),
            CompiledStatementKind::Prompt { line, choices } => {
                if let Some(line) = line {
                    self.line(*line, index);
                }
                let first = choices.start.as_u32();
                for choice_index in first..first + choices.len {
                    let choice = &dialogue.choices[choice_index as usize];
                    self.push(
                        |_| CoverageUnit::Choice(choice.id.clone()),
                        choice.source_map,
                        Place::Choice(ChoiceIndex::new(choice_index)),
                    );
                }
            }
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                for (arm, label, range) in [
                    (BranchArm::Then, "then", then_statements),
                    (BranchArm::Else, "else", else_statements),
                ] {
                    self.push(
                        |walk| {
                            CoverageUnit::Arm(ArmKey::new(walk.span(statement.source_map), label))
                        },
                        statement.source_map,
                        Place::Arm(index, arm),
                    );
                    self.range(*range);
                }
            }
            CompiledStatementKind::Match { arms, .. } => {
                let first = arms.start.as_u32();
                for arm_index in first..first + arms.len {
                    let arm = &dialogue.match_arms[arm_index as usize];
                    let label = match &arm.pattern {
                        CompiledMatchPattern::Variant(variant) => variant.as_str(),
                        CompiledMatchPattern::Wildcard => "_",
                    };
                    self.push(
                        |walk| {
                            CoverageUnit::Arm(ArmKey::new(walk.span(statement.source_map), label))
                        },
                        arm.source_map,
                        Place::Arm(index, BranchArm::Match(MatchArmIndex::new(arm_index))),
                    );
                    self.range(arm.statements);
                }
            }
            CompiledStatementKind::Divert(_)
            | CompiledStatementKind::Effect(_)
            | CompiledStatementKind::End => {}
        }
    }

    fn line(&mut self, index: LineIndex, statement: StatementIndex) {
        let line = &self.dialogue.lines[index.as_u32() as usize];
        self.push(
            |_| CoverageUnit::Line(line.id.clone()),
            line.source_map,
            Place::Statement(statement),
        );
    }
}
