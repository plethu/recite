//! Every coverage unit a compiled dialogue declares, in block and statement order.

use std::collections::BTreeSet;

use recite_core::SourceSpan;
use recite_core::compiled::{
    BranchArm, CompiledDialogue, CompiledMatchPattern, CompiledStatementKind, MatchArmIndex,
    SourceMapIndex, StatementIndex, StatementRange,
};

use super::{ArmKey, CoverageUnit};

/// A unit together with where it lives, before any run is observed.
pub(super) struct InventoryItem {
    pub(super) unit: CoverageUnit,
    pub(super) block: usize,
    pub(super) location: SourceSpan,
    /// The compiled address of a branch arm, which runs report instead of the location key.
    pub(super) arm: Option<(StatementIndex, BranchArm)>,
}

pub(super) fn inventory(dialogue: &CompiledDialogue) -> Vec<InventoryItem> {
    let mut walk = Walk {
        dialogue,
        seen: BTreeSet::new(),
        items: Vec::new(),
        block: 0,
    };
    for (index, block) in dialogue.blocks.iter().enumerate() {
        walk.block = index;
        walk.push(
            CoverageUnit::Block(block.id.clone()),
            block.source_map,
            None,
        );
    }
    for (index, block) in dialogue.blocks.iter().enumerate() {
        walk.block = index;
        walk.range(block.statements);
    }
    walk.items
}

struct Walk<'a> {
    dialogue: &'a CompiledDialogue,
    seen: BTreeSet<u32>,
    items: Vec<InventoryItem>,
    block: usize,
}

impl Walk<'_> {
    fn push(
        &mut self,
        unit: CoverageUnit,
        source_map: SourceMapIndex,
        arm: Option<(StatementIndex, BranchArm)>,
    ) {
        self.items.push(InventoryItem {
            unit,
            block: self.block,
            location: self.span(source_map).clone(),
            arm,
        });
    }

    fn span(&self, source_map: SourceMapIndex) -> &SourceSpan {
        &self.dialogue.source_maps[source_map.as_u32() as usize].span
    }

    fn range(&mut self, range: StatementRange) {
        let start = range.start.as_u32();
        for index in start..start + range.len {
            if self.seen.insert(index) {
                self.statement(StatementIndex::new(index));
            }
        }
    }

    fn statement(&mut self, index: StatementIndex) {
        let dialogue = self.dialogue;
        let statement = &dialogue.statements[index.as_u32() as usize];
        match &statement.kind {
            CompiledStatementKind::Line(line) => self.line(line.as_u32()),
            CompiledStatementKind::Prompt { line, choices } => {
                if let Some(line) = line {
                    self.line(line.as_u32());
                }
                let first = choices.start.as_u32() as usize;
                for choice in &dialogue.choices[first..first + choices.len as usize] {
                    self.push(
                        CoverageUnit::Choice(choice.id.clone()),
                        choice.source_map,
                        None,
                    );
                }
            }
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                let at = self.span(statement.source_map).clone();
                for (arm, label, range) in [
                    (BranchArm::Then, "then", then_statements),
                    (BranchArm::Else, "else", else_statements),
                ] {
                    self.push(
                        CoverageUnit::Arm(ArmKey::new(&at, label)),
                        statement.source_map,
                        Some((index, arm)),
                    );
                    self.range(*range);
                }
            }
            CompiledStatementKind::Match { arms, .. } => {
                let at = self.span(statement.source_map).clone();
                let first = arms.start.as_u32();
                for arm_index in first..first + arms.len {
                    let arm = &dialogue.match_arms[arm_index as usize];
                    let label = match &arm.pattern {
                        CompiledMatchPattern::Variant(variant) => variant.as_str(),
                        CompiledMatchPattern::Wildcard => "_",
                    };
                    self.push(
                        CoverageUnit::Arm(ArmKey::new(&at, label)),
                        arm.source_map,
                        Some((index, BranchArm::Match(MatchArmIndex::new(arm_index)))),
                    );
                    self.range(arm.statements);
                }
            }
            CompiledStatementKind::Divert(_)
            | CompiledStatementKind::Effect(_)
            | CompiledStatementKind::End => {}
        }
    }

    fn line(&mut self, index: u32) {
        let line = &self.dialogue.lines[index as usize];
        self.push(CoverageUnit::Line(line.id.clone()), line.source_map, None);
    }
}
