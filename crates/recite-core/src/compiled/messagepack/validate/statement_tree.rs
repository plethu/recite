use crate::compiled::{
    CompiledBlock, CompiledMatchArm, CompiledStatement, CompiledStatementKind, StatementIndex,
    StatementRange,
};

use super::{CompiledAssetDecodeError, malformed};

#[cfg(test)]
mod tests;

// Expects every range to be in bounds. A successful nonempty claim consumes at
// least one new statement, so the walk stops at the first overlapping claim.
pub(super) fn validate(
    blocks: &[CompiledBlock],
    statements: &[CompiledStatement],
    match_arms: &[CompiledMatchArm],
    mut visit_arm: impl FnMut(),
) -> Result<(), CompiledAssetDecodeError> {
    let mut owned = vec![false; statements.len()];
    let mut claim = |parent: Option<StatementIndex>, range: StatementRange| {
        let start = range.start.as_u32() as usize;
        if let Some(parent) = parent.filter(|&parent| !range.is_empty() && range.start <= parent) {
            return Err(malformed(format!(
                "statement {} owns a nested statement range that does not follow it",
                parent.as_u32()
            )));
        }
        let end = start + range.len as usize;
        for (offset, owned) in owned[start..end].iter_mut().enumerate() {
            if std::mem::replace(owned, true) {
                return Err(malformed(format!(
                    "statement {} belongs to more than one statement range",
                    start + offset
                )));
            }
        }
        Ok(())
    };

    for block in blocks {
        claim(None, block.statements)?;
    }
    // Disjoint ranges can walk directly. Repeated empty bodies can spend this
    // budget only once before the successor table skips them.
    let mut direct_budget = match_arms.len();
    let mut nonempty = None;
    for (index, statement) in (0..).zip(statements) {
        let parent = StatementIndex::new(index);
        match &statement.kind {
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                claim(Some(parent), *then_statements)?;
                claim(Some(parent), *else_statements)?;
            }
            CompiledStatementKind::Match { arms, .. } if !arms.is_empty() => {
                let mut ordinal = arms.start.as_u32() as usize;
                let end = ordinal + arms.len as usize;
                while ordinal < end {
                    if direct_budget > 0 {
                        direct_budget -= 1;
                    } else {
                        let next = nonempty
                            .get_or_insert_with(|| next_nonempty(match_arms, &mut visit_arm));
                        visit_arm();
                        ordinal = next[ordinal];
                        if ordinal >= end {
                            break;
                        }
                    }
                    visit_arm();
                    claim(Some(parent), match_arms[ordinal].statements)?;
                    ordinal += 1;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn next_nonempty(arms: &[CompiledMatchArm], visit_arm: &mut impl FnMut()) -> Vec<usize> {
    let mut next = arms.len();
    let mut offsets = vec![next; arms.len()];
    for (ordinal, (arm, offset)) in arms.iter().zip(&mut offsets).enumerate().rev() {
        visit_arm();
        if !arm.statements.is_empty() {
            next = ordinal;
        }
        *offset = next;
    }
    offsets
}
