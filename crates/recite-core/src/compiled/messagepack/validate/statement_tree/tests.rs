use crate::compiled::{
    CompiledConditionCall, CompiledMatchPattern, MatchArmIndex, MatchArmRange, SourceMapIndex,
};

use super::*;

fn statement(kind: CompiledStatementKind) -> CompiledStatement {
    CompiledStatement {
        kind,
        source_map: SourceMapIndex::new(0),
    }
}

fn matched(start: u32, len: u32) -> CompiledStatement {
    statement(CompiledStatementKind::Match {
        scrutinee: CompiledConditionCall {
            function: "check".into(),
            args: vec![],
        },
        arms: MatchArmRange::new(MatchArmIndex::new(start), len),
    })
}

fn arm(start: u32, len: u32) -> CompiledMatchArm {
    CompiledMatchArm {
        pattern: CompiledMatchPattern::Wildcard,
        statements: StatementRange::new(StatementIndex::new(start), len),
        source_map: SourceMapIndex::new(0),
    }
}

#[test]
fn shared_empty_intervals_switch_to_bounded_successor_lookups() {
    const COUNT: u32 = 8192;
    let count = COUNT as usize;
    let mut statements = vec![matched(0, COUNT); count];
    statements.push(statement(CompiledStatementKind::End));
    let mut arms = vec![arm(0, 0); count];
    let mut visits = 0;
    validate(&[], &statements, &arms, || visits += 1).unwrap();
    assert_eq!(visits, 3 * count - 1);

    arms[count - 1] = arm(COUNT, 1);
    visits = 0;
    let error = validate(&[], &statements, &arms, || visits += 1).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("statement 8192 belongs to more than one statement range")
    );
    assert_eq!(visits, 2 * count + 2);
}

#[test]
fn disjoint_nonempty_intervals_visit_each_claim_once() {
    const COUNT: u32 = 8192;
    let count = COUNT as usize;
    let statements: Vec<_> = (0..COUNT)
        .map(|ordinal| matched(ordinal, 1))
        .chain((0..COUNT).map(|_| statement(CompiledStatementKind::End)))
        .collect();
    let arms: Vec<_> = (0..COUNT).map(|ordinal| arm(COUNT + ordinal, 1)).collect();
    let mut visits = 0;
    validate(&[], &statements, &arms, || visits += 1).unwrap();
    assert_eq!(visits, count);
}

#[test]
fn skips_empty_backward_bodies_but_keeps_forwardness_and_claim_order() {
    let statements = [
        matched(0, 3),
        matched(1, 2),
        statement(CompiledStatementKind::End),
        statement(CompiledStatementKind::End),
    ];
    validate(&[], &statements, &[arm(2, 1), arm(0, 0), arm(0, 0)], || {}).unwrap();
    let error = validate(&[], &statements, &[arm(2, 1), arm(0, 0), arm(1, 1)], || {}).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("statement 1 owns a nested statement range that does not follow it")
    );
    validate(&[], &[matched(1, 0)], &[arm(0, 1)], || {
        panic!("empty match probed arms")
    })
    .unwrap();
}

#[test]
fn switching_mid_range_does_not_claim_an_unreferenced_arm() {
    let statements = [matched(0, 2), matched(0, 2), matched(0, 2)];
    let arms = [arm(0, 0), arm(0, 0), arm(0, 1)];
    let mut visits = 0;
    validate(&[], &statements, &arms, || visits += 1).unwrap();
    assert_eq!(visits, 8);
}
