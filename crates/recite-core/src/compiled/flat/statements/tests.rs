use super::super::strings::StringBudget;
use crate::compiled::flat::tests::encode::encode_statements as encode;
use crate::compiled::{
    BlockIndex, CompiledDialogue, CompiledMatchPattern, CompiledStatementKind, LineIndex,
    MatchArmIndex, StatementIndex, canonical_compiled_dialogue_fingerprint,
    decode_compiled_dialogue_messagepack, encode_compiled_dialogue_messagepack,
};

use super::super::condition::{NodeView, Root, RootView};
use super::super::scene::{self, Scene};
use super::super::tests::packing::{set_table_word as set, table_start};
use super::super::{index, word};
use super::row::ABSENT;
use super::{
    ARM_TABLE, Pattern, STATEMENT_TABLE, StatementError as Error, StatementKind, StatementOwner,
    condition_roots,
};

mod fixture;

use super::super::tests::fixture::{
    arm, arms, call, matched, range, statement, statement_payload as payload,
};
use fixture::Asset;

const STATEMENT_LEN: usize = super::WIDTHS[0] as usize;
const ARM_LEN: usize = super::WIDTHS[1] as usize;

fn round_trip(dialogue: &CompiledDialogue) -> CompiledDialogue {
    decode_compiled_dialogue_messagepack(&encode_compiled_dialogue_messagepack(dialogue).unwrap())
        .unwrap()
}

fn reject(asset: &Asset, dialogue: &CompiledDialogue, error: Error) {
    let mut budget = StringBudget::new(asset.budget);
    assert_eq!(asset.read(dialogue, &mut budget, |_, _, _| ()), Err(error));
    assert_eq!(budget, StringBudget::new(asset.budget));
}

#[test]
fn v0_parity_preserves_variants_ranges_and_unowned_rows() {
    use StatementOwner::{Block, IfElse, IfThen, MatchArm, Unowned};

    let input = CompiledDialogue::new(payload());
    let owned = round_trip(&input);
    assert_eq!(owned.statements, input.statements);
    assert_eq!(owned.match_arms, input.match_arms);
    let asset = Asset::new(&owned);
    assert_eq!(asset.bytes, Asset::new(&input).bytes);
    let mut budget = StringBudget::new(asset.budget);
    asset.read(&owned, &mut budget, |rows, forest, envelope| {
        assert_eq!((STATEMENT_TABLE, ARM_TABLE), (30, 31));
        assert_eq!((rows.statement_count(), rows.arm_count()), (13, 5));
        assert!(rows.statement(StatementIndex::new(13)).is_err());
        assert!(rows.arm(MatchArmIndex::new(5)).is_err());
        let block = Block(BlockIndex::new(0));
        let owners = [
            block, block, block, block, IfThen(StatementIndex::new(0)), IfElse(StatementIndex::new(0)),
            MatchArm(MatchArmIndex::new(0)), MatchArm(MatchArmIndex::new(1)),
            Unowned, Unowned, Unowned, IfThen(StatementIndex::new(9)), MatchArm(MatchArmIndex::new(3)),
        ];
        let mut root_number = asset.consumed;
        for (ordinal, (expected, owner)) in (0..).zip(owned.statements.iter().zip(owners)) {
            let view = rows.statement(StatementIndex::new(ordinal)).unwrap();
            assert_eq!(view.source_map, expected.source_map);
            assert_eq!(view.owner, owner);
            let kind = match &expected.kind {
                CompiledStatementKind::Line(line) => StatementKind::Line(*line),
                CompiledStatementKind::Prompt { line, choices } => StatementKind::Prompt { line: *line, choices: *choices },
                CompiledStatementKind::Divert(target) => StatementKind::Divert(target.clone()),
                CompiledStatementKind::Effect(effect) => StatementKind::Effect(*effect),
                CompiledStatementKind::End => StatementKind::End,
                CompiledStatementKind::If { condition, then_statements, else_statements } => {
                    let RootView::Expression(node) = forest.root(root_number).unwrap() else { panic!("expected expression"); };
                    let NodeView::Call(call_index) = forest.node(node).unwrap() else { panic!("expected call"); };
                    assert_eq!(condition, &crate::compiled::CompiledConditionExpression::Call(
                        call(forest.call(call_index).unwrap().function),
                    ));
                    let root = root_number;
                    root_number += 1;
                    StatementKind::If { root, then_statements: *then_statements, else_statements: *else_statements }
                }
                CompiledStatementKind::Match { scrutinee, arms } => {
                    let RootView::DirectCall(call) = forest.root(root_number).unwrap() else { panic!("expected direct call"); };
                    assert_eq!(forest.call(call).unwrap().function, scrutinee.function);
                    let root = root_number;
                    root_number += 1;
                    StatementKind::Match { root, arms: *arms }
                }
            };
            assert_eq!(view.kind, kind);
        }

        for (ordinal, (expected, owner)) in (0..).zip(owned.match_arms.iter().zip([Some(1), Some(1), None, Some(10), None])) {
            let view = rows.arm(MatchArmIndex::new(ordinal)).unwrap();
            assert_eq!(view.source_map, expected.source_map);
            assert_eq!(view.statements, expected.statements);
            assert_eq!(view.owner, owner.map(StatementIndex::new));
            match &expected.pattern {
                CompiledMatchPattern::Wildcard => assert_eq!(view.pattern, Pattern::Wildcard),
                CompiledMatchPattern::Variant(value) => {
                    assert_eq!(view.pattern, Pattern::Variant(value));
                    let table = envelope.table(ARM_TABLE).unwrap();
                    let row = table.row(ordinal).unwrap();
                    let original = envelope.body_pool().get(word(row, 4).unwrap(), word(row, 8).unwrap()).unwrap();
                    assert!(matches!(view.pattern, Pattern::Variant(actual) if std::ptr::eq(actual, original)));
                }
            }
        }
    }).unwrap();
    assert_eq!(budget.remaining(), 0);
}

#[test]
fn malformed_tags_indices_ranges_and_links_are_rejected() {
    let dialogue = CompiledDialogue::new(payload());
    for (table, byte, value, error) in [
        (STATEMENT_TABLE, 0, 8, Error::Tag),
        (STATEMENT_TABLE, 4, 0, Error::Root), // Choice root reuse.
        (STATEMENT_TABLE, 4, 3, Error::Root), // Root skip.
        (STATEMENT_TABLE, 8, 0, Error::Owner), // Backward/cyclic non-empty if.
        (STATEMENT_TABLE, 8, u32::MAX, Error::Range),
        (STATEMENT_TABLE, 16, 4, Error::Owner), // If sides alias.
        (STATEMENT_TABLE, 24, 2, Error::Index),
        (STATEMENT_TABLE, 28, 9, Error::Owner),
        (STATEMENT_TABLE, 32, 1, Error::Owner), // Missing block.
        (STATEMENT_TABLE, STATEMENT_LEN + 8, 1, Error::Owner), // Arm outside owner's interval.
        (STATEMENT_TABLE, 2 * STATEMENT_LEN + 4, 2, Error::Index),
        (STATEMENT_TABLE, 2 * STATEMENT_LEN + 12, 0, Error::Prompt),
        (
            STATEMENT_TABLE,
            2 * STATEMENT_LEN + 12,
            u32::MAX,
            Error::Range,
        ),
        (STATEMENT_TABLE, 3 * STATEMENT_LEN + 4, 1, Error::Index),
        (STATEMENT_TABLE, 4 * STATEMENT_LEN + 4, 2, Error::Index),
        (STATEMENT_TABLE, 5 * STATEMENT_LEN + 4, 1, Error::Index),
        (STATEMENT_TABLE, 6 * STATEMENT_LEN + 4, 1, Error::Tag),
        (STATEMENT_TABLE, 7 * STATEMENT_LEN + 4, 1, Error::Tag),
        (STATEMENT_TABLE, 7 * STATEMENT_LEN + 32, 2, Error::Owner), // Statement claims an empty arm.
        (STATEMENT_TABLE, 8 * STATEMENT_LEN + 32, 1, Error::Owner), // Noncanonical unowned.
        (STATEMENT_TABLE, 9 * STATEMENT_LEN + 16, 14, Error::Range), // Empty out of bounds.
        (ARM_TABLE, 0, 2, Error::Tag),
        (ARM_TABLE, 8, 1, Error::String), // Split the UTF-8 scalar.
        (ARM_TABLE, 12, 1, Error::Owner), // Nonempty body starts at the Match.
        (ARM_TABLE, 16, u32::MAX, Error::Range),
        (ARM_TABLE, 20, 2, Error::Index),
        (ARM_TABLE, 24, 0, Error::Owner), // If cannot own an arm.
        (ARM_TABLE, 24, 99, Error::Owner),
        (ARM_TABLE, 24, ABSENT, Error::Owner), // Missing reverse Match link.
        (ARM_TABLE, ARM_LEN + 4, 1, Error::Tag), // Wildcard with a string ref.
        (ARM_TABLE, 28, u32::MAX, Error::ArmPrefix),
        (ARM_TABLE, ARM_LEN + 28, 1, Error::ArmPrefix), // Nonempty count fails to advance.
        (ARM_TABLE, 2 * ARM_LEN + 28, 3, Error::ArmPrefix), // Empty count advances.
        (ARM_TABLE, 2 * ARM_LEN + 24, 1, Error::Owner), // Empty arm has a reverse link.
        (ARM_TABLE, 4 * ARM_LEN + 28, 3, Error::ArmPrefix), // Unowned nonempty arm counts.
        (ARM_TABLE, 4 * ARM_LEN + 24, 1, Error::Owner), // Unowned nonempty arm gains unrelated owner.
        (ARM_TABLE, 4 * ARM_LEN + 12, 13, Error::Range), // Unowned arm bounds.
    ] {
        let mut asset = Asset::new(&dialogue);
        set(&mut asset.bytes, table, byte, value);
        reject(&asset, &dialogue, error);
    }
}

#[test]
fn requires_exact_condition_kinds_and_exhaustion() {
    let dialogue = CompiledDialogue::new(payload());
    let mut roots: Vec<_> = condition_roots(&dialogue.statements).collect();
    roots.swap(0, 1);
    reject(&Asset::pack(&dialogue, &roots, 0), &dialogue, Error::Root);
    roots.swap(0, 1);
    reject(
        &Asset::pack(&dialogue, &roots[..3], 0),
        &dialogue,
        Error::Root,
    );
    let trailing = call("extra");
    roots.push(Root::DirectCall(&trailing));
    reject(&Asset::pack(&dialogue, &roots, 0), &dialogue, Error::Root);
}

#[test]
fn orphan_arm_cannot_hide_overlapping_block_claims() {
    let mut input = payload();
    input.statements = vec![statement(CompiledStatementKind::End); 4];
    input.match_arms = vec![arm(CompiledMatchPattern::Wildcard, range(2, 2))];
    input.blocks[0].statements = range(0, 2);
    let mut second = input.blocks[0].clone();
    second.statements = range(2, 2);
    input.blocks.push(second);
    let mut asset = Asset::new(&CompiledDialogue::new(input.clone()));
    input.blocks[1].statements = range(0, 2);
    for ordinal in 2..4 {
        set(
            &mut asset.bytes,
            STATEMENT_TABLE,
            ordinal * STATEMENT_LEN + 28,
            4,
        );
        set(
            &mut asset.bytes,
            STATEMENT_TABLE,
            ordinal * STATEMENT_LEN + 32,
            0,
        );
    }
    reject(&asset, &CompiledDialogue::new(input), Error::Owner);
}

#[test]
fn v0_shared_empty_arms_keep_ranges_ordinals_and_identity() {
    let mut input = payload();
    input.blocks[0].statements = range(0, 0);
    input.statements = [
        matched(arms(0, 2)),
        matched(arms(1, 2)),
        CompiledStatementKind::End,
        CompiledStatementKind::End,
        matched(arms(4, 0)),
    ]
    .map(statement)
    .to_vec();
    input.match_arms = vec![
        arm(CompiledMatchPattern::Wildcard, range(2, 1)),
        arm(CompiledMatchPattern::Variant("shared".into()), range(0, 0)),
        arm(CompiledMatchPattern::Variant("owned".into()), range(3, 1)),
        arm(CompiledMatchPattern::Variant(String::new()), range(5, 0)),
    ];
    let owned = round_trip(&CompiledDialogue::new(input.clone()));
    assert_eq!(owned.match_arms, input.match_arms);
    assert_eq!(owned.statements, input.statements);
    let bytes = scene::encode(&owned).unwrap();
    let scene = Scene::read(&bytes).unwrap();
    let fingerprint = scene.fingerprint().unwrap();
    let mut canonical = Vec::new();
    scene.write_canonical(&mut canonical).unwrap();
    assert_eq!(
        canonical,
        encode_compiled_dialogue_messagepack(&owned).unwrap()
    );
    assert_eq!(
        fingerprint,
        canonical_compiled_dialogue_fingerprint(&owned).unwrap()
    );
    assert_eq!(scene.statements.arm_count(), 4);
    let shared = scene.statements.arm(MatchArmIndex::new(1)).unwrap();
    assert_eq!(shared.pattern, Pattern::Variant("shared"));
    assert_eq!(shared.statements, range(0, 0));
    assert_eq!(shared.owner, None);
    for (ordinal, expected) in [(0, arms(0, 2)), (1, arms(1, 2)), (4, arms(4, 0))] {
        assert!(matches!(
            scene.statements.statement(StatementIndex::new(ordinal)).unwrap().kind,
            StatementKind::Match { arms, .. } if arms == expected
        ));
    }
    for (ordinal, owner) in [(2, 0), (3, 2)] {
        assert_eq!(
            scene
                .statements
                .statement(StatementIndex::new(ordinal))
                .unwrap()
                .owner,
            StatementOwner::MatchArm(MatchArmIndex::new(owner)),
        );
    }

    let mut malformed = Asset::new(&owned);
    set(&mut malformed.bytes, STATEMENT_TABLE, 12, 3);
    reject(&malformed, &owned, Error::Owner); // Both matches cover a nonempty arm.

    let mut malformed = Asset::new(&owned);
    set(
        &mut malformed.bytes,
        STATEMENT_TABLE,
        4 * STATEMENT_LEN + 8,
        5,
    );
    reject(&malformed, &owned, Error::Range); // Empty interval starts beyond the boundary.

    input.statements[0] = statement(matched(arms(0, 3)));
    let overlapping = CompiledDialogue::new(input);
    let error = encode_compiled_dialogue_messagepack(&overlapping).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("statement 3 belongs to more than one statement range")
    );
    let mut pool = String::from("prefix");
    assert_eq!(encode(&overlapping, 0, &mut pool, 0), Err(Error::Owner));
    assert_eq!(pool, "prefix");
}

#[test]
fn v0_decode_still_checks_unowned_arm_ranges_and_source_maps() {
    use serde_value::Value;

    let canonical =
        encode_compiled_dialogue_messagepack(&CompiledDialogue::new(payload())).unwrap();
    for (field, value, message) in [
        (
            1,
            Value::Seq(vec![Value::U32(14), Value::U32(0)]),
            "match arm statements",
        ),
        (2, Value::U32(99), "match arm source map"),
    ] {
        let mut tables: Vec<Value> = rmp_serde::from_slice(&canonical).unwrap();
        let Value::Seq(arms) = &mut tables[5] else {
            panic!("expected arm table");
        };
        let Value::Seq(unowned) = &mut arms[4] else {
            panic!("expected arm tuple");
        };
        unowned[field] = value;
        let wire = rmp_serde::to_vec(&tables).unwrap();
        let error = decode_compiled_dialogue_messagepack(&wire).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn encode_rolls_back_on_a_later_arm_and_rejects_reserved_prompt_line() {
    let mut input = payload();
    input.match_arms[4].source_map = crate::compiled::SourceMapIndex::new(2);
    let mut pool = String::from("prefix");
    assert_eq!(
        encode(&CompiledDialogue::new(input), 0, &mut pool, 0),
        Err(Error::Index)
    );
    assert_eq!(pool, "prefix");

    let mut input = payload();
    let CompiledStatementKind::Prompt { line, .. } = &mut input.statements[2].kind else {
        panic!("expected prompt");
    };
    *line = Some(LineIndex::new(ABSENT));
    assert_eq!(
        encode(&CompiledDialogue::new(input), 0, &mut pool, 0),
        Err(Error::Index)
    );
    assert_eq!(pool, "prefix");
}

fn count_owner_visits<T>(work: impl FnOnce() -> T) -> (T, usize) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            OWNER_VISITS.with(|visits| visits.set(None));
        }
    }
    OWNER_VISITS.with(|visits| assert_eq!(visits.replace(Some(0)), None));
    let _reset = Reset;
    let result = work();
    (result, OWNER_VISITS.with(|visits| visits.get().unwrap()))
}

#[test]
fn disjoint_ownership_has_linear_encoder_and_reader_work() {
    const COUNT: u32 = 8192;
    let size = index(COUNT).unwrap();
    let mut input = payload();
    input.blocks[0].statements = range(0, COUNT);
    input.statements = (0..COUNT)
        .map(|ordinal| statement(matched(arms(ordinal, 1))))
        .chain((0..COUNT).map(|_| statement(CompiledStatementKind::End)))
        .collect();
    input.match_arms = (0..COUNT)
        .map(|ordinal| arm(CompiledMatchPattern::Wildcard, range(COUNT + ordinal, 1)))
        .collect();
    let dialogue = CompiledDialogue::new(input);
    let (asset, encoded_work) = count_owner_visits(|| Asset::new(&dialogue));
    let mut budget = StringBudget::new(asset.budget);
    let (result, read_work) = count_owner_visits(|| {
        asset.read(&dialogue, &mut budget, |rows, _, _| {
            assert_eq!(rows.statement_count(), COUNT * 2);
            assert_eq!(rows.arm_count(), COUNT);
            let last = rows.statement(StatementIndex::new(COUNT * 2 - 1)).unwrap();
            assert_eq!(
                last.owner,
                StatementOwner::MatchArm(MatchArmIndex::new(COUNT - 1))
            );
        })
    });
    result.unwrap();
    assert_eq!(encoded_work, 8 * size);
    assert_eq!(read_work, 8 * size + 1);
}

#[test]
fn repeated_full_arm_ranges_are_bounded_and_late_nonempty_overlap_wins() {
    const COUNT: u32 = 8192;
    let size = index(COUNT).unwrap();
    let mut input = payload();
    input.blocks[0].statements = range(0, 0);
    input.statements = vec![statement(matched(arms(0, 0))); size];
    input.match_arms = vec![arm(CompiledMatchPattern::Wildcard, range(0, 0)); size];

    input.statements.fill(statement(matched(arms(0, COUNT))));
    let dialogue = CompiledDialogue::new(input.clone());
    let (asset, encoded_work) = count_owner_visits(|| Asset::new(&dialogue));
    assert_eq!(encoded_work, 4 * size);
    let mut budget = StringBudget::new(asset.budget);
    let (result, read_work) = count_owner_visits(|| {
        asset.read(&dialogue, &mut budget, |rows, _, _| {
            assert_eq!(rows.statement_count(), COUNT);
            let last = rows.arm(MatchArmIndex::new(COUNT - 1)).unwrap();
            assert_eq!(last.statements, range(0, 0));
            assert_eq!(last.owner, None);
        })
    });
    result.unwrap();
    assert_eq!(read_work, 6 * size + 1);

    input.statements.push(statement(CompiledStatementKind::End));
    input.match_arms[size - 1].statements = range(COUNT, 1);
    let mut pool = String::new();
    let (result, encoded_work) =
        count_owner_visits(|| encode(&CompiledDialogue::new(input.clone()), 0, &mut pool, 0));
    assert_eq!(result, Err(Error::Owner));
    assert_eq!(encoded_work, 2 * size + 1);
    assert_eq!(pool, "");

    input.statements[1..size].fill(statement(matched(arms(0, COUNT - 1))));
    let dialogue = CompiledDialogue::new(input);
    let mut asset = Asset::new(&dialogue);
    set(&mut asset.bytes, STATEMENT_TABLE, STATEMENT_LEN + 12, COUNT);
    let (_, read_work) = count_owner_visits(|| reject(&asset, &dialogue, Error::Owner));
    assert_eq!(read_work, 2 * size + 7);
}

#[test]
fn every_variant_reference_is_budgeted_including_unowned_arms() {
    let mut input = payload();
    let variant = "鍵".repeat(16 * 1024);
    input.match_arms[0].pattern = CompiledMatchPattern::Variant(variant.clone());
    let dialogue = CompiledDialogue::new(input);
    let mut asset = Asset::new(&dialogue);
    let mut budget = StringBudget::new(asset.budget);
    asset
        .read(&dialogue, &mut budget, |rows, _, _| {
            assert_eq!(
                rows.arm(MatchArmIndex::new(0)).unwrap().pattern,
                Pattern::Variant(&variant)
            );
            assert_eq!(rows.arm(MatchArmIndex::new(4)).unwrap().owner, None);
        })
        .unwrap();
    assert_eq!(budget.remaining(), 0);

    let start = table_start(&asset.bytes, ARM_TABLE);
    asset
        .bytes
        .copy_within(start + 4..start + 12, start + 4 * ARM_LEN + 4);
    reject(&asset, &dialogue, Error::StringBudget);
}

thread_local! {
    static OWNER_VISITS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

pub(super) fn visit_owner() {
    OWNER_VISITS.with(|visits| {
        if let Some(count) = visits.get() {
            visits.set(Some(count + 1));
        }
    });
}
