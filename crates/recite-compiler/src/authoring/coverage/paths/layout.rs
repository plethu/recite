//! Which statement play comes to after each other one.

use recite_core::compiled::{
    BlockIndex, CompiledDialogue, CompiledStatementKind, StatementIndex, StatementRange,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Point {
    Statement(StatementIndex),
    End,
}

pub(super) struct Layout {
    after: Vec<Point>,
    block: Vec<BlockIndex>,
}

impl Layout {
    pub(super) fn new(dialogue: &CompiledDialogue) -> Self {
        let mut layout = Self {
            after: vec![Point::End; dialogue.statements.len()],
            block: vec![BlockIndex::new(0); dialogue.statements.len()],
        };
        for (block, row) in (0..).map(BlockIndex::new).zip(&dialogue.blocks) {
            let mut ranges = vec![(row.statements, Point::End)];
            while let Some((range, leaving)) = ranges.pop() {
                let start = range.start.as_u32();
                let end = start + range.len;
                for index in start..end {
                    let after = if index + 1 < end {
                        Point::Statement(StatementIndex::new(index + 1))
                    } else {
                        leaving
                    };
                    layout.after[index as usize] = after;
                    layout.block[index as usize] = block;
                    let kind = &dialogue.statements[index as usize].kind;
                    ranges.extend(nested(dialogue, kind).map(|range| (range, after)));
                }
            }
        }
        layout
    }

    /// Where play goes once `statement` and all inside it are done.
    pub(super) fn after(&self, statement: StatementIndex) -> Point {
        self.after[statement.as_u32() as usize]
    }

    pub(super) fn block(&self, statement: StatementIndex) -> BlockIndex {
        self.block[statement.as_u32() as usize]
    }
}

/// The first statement of `range`, or `leaving` when it's empty.
pub(super) fn enter(range: StatementRange, leaving: Point) -> Point {
    if range.len == 0 {
        leaving
    } else {
        Point::Statement(range.start)
    }
}

fn nested(
    dialogue: &CompiledDialogue,
    kind: &CompiledStatementKind,
) -> impl Iterator<Item = StatementRange> {
    let (first, second, arms) = match kind {
        CompiledStatementKind::If {
            then_statements,
            else_statements,
            ..
        } => (Some(*then_statements), Some(*else_statements), 0..0),
        CompiledStatementKind::Match { arms, .. } => {
            let start = arms.start.as_u32() as usize;
            (None, None, start..start + arms.len as usize)
        }
        _ => (None, None, 0..0),
    };
    first
        .into_iter()
        .chain(second)
        .chain(dialogue.match_arms[arms].iter().map(|arm| arm.statements))
}
