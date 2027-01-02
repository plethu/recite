use std::ptr;

use crate::ScalarValue;
use crate::compiled::{
    CompiledArgument as Arg, CompiledConditionCall as Call, CompiledConditionExpression as Expr,
};

use super::super::argument::ArgumentView;
use super::super::scalar::{ScalarError, ScalarView};
use super::super::{ENTRY_LEN, PREFIX_LEN, body_pool_offset, index, word, write};
use super::{
    ARGUMENT_TABLE, ArgumentError, CALL_TABLE, CONDITION_WIDTHS, ConditionError, Conditions,
    Envelope, EnvelopeError, MAX_COMPILED_CONDITION_DEPTH, NODE_TABLE, NodeView, ROOT_TABLE, Root,
    RootView, encode, table_byte_lengths,
};

const WIDTHS: [u32; ARGUMENT_TABLE + 1] = {
    let mut widths = [4; ARGUMENT_TABLE + 1];
    let mut i = 0;
    while i < CONDITION_WIDTHS.len() {
        widths[ROOT_TABLE + i] = CONDITION_WIDTHS[i];
        i += 1;
    }
    widths
};

fn call(name: &str, args: Vec<Arg>) -> Call {
    Call {
        function: name.into(),
        args,
    }
}

fn leaf(name: &str) -> Expr {
    Expr::Call(call(name, vec![]))
}

fn fixture(roots: &[Root<'_>]) -> Vec<u8> {
    let mut lengths = [0; WIDTHS.len()];
    lengths[ROOT_TABLE..].copy_from_slice(&table_byte_lengths(roots).unwrap());
    let offset = body_pool_offset(&WIDTHS, &lengths).unwrap();
    let mut pool = String::new();
    let tables = encode(roots, &mut pool, offset).unwrap();
    pack(&tables, &pool)
}

fn pack(tables: &[Vec<u8>; 4], pool: &str) -> Vec<u8> {
    let mut rows: [&[u8]; WIDTHS.len()] = [&[]; WIDTHS.len()];
    for (target, table) in rows[ROOT_TABLE..].iter_mut().zip(tables) {
        *target = table;
    }
    write(&WIDTHS, &rows, pool, "header").unwrap()
}

fn table_start(bytes: &[u8], table: usize) -> usize {
    index(word(bytes, PREFIX_LEN + ENTRY_LEN * table).unwrap()).unwrap()
}

fn set_word(bytes: &mut [u8], table: usize, offset: usize, value: u32) {
    let start = table_start(bytes, table) + offset;
    bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_error(bytes: &[u8]) -> ConditionError {
    {
        let envelope = &Envelope::read(bytes, &WIDTHS).unwrap();
        Conditions::read(envelope, &mut envelope.body_strings.len())
    }
    .unwrap_err()
}

#[test]
fn roundtrips_mixed_roots_and_borrows_calls_and_arguments() {
    let first = Expr::And(vec![
        Expr::Not(Box::new(leaf("否定"))),
        Expr::Or(vec![
            Expr::Call(call(
                "条件.check",
                vec![
                    Arg::Identifier("Cafe\u{301}".into()),
                    Arg::Value(ScalarValue::from("応答")),
                    Arg::Value(ScalarValue::Integer(i64::MIN)),
                    Arg::Value(ScalarValue::Float(-0.0)),
                    Arg::Value(ScalarValue::Boolean(true)),
                ],
            )),
            leaf("elsewhere"),
        ]),
    ]);
    let direct = call("選択", vec![Arg::Identifier("変数".into())]);
    let last = leaf("last");
    let bytes = fixture(&[
        Root::Expression(&first),
        Root::DirectCall(&direct),
        Root::Expression(&last),
    ]);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let forest = Conditions::read(&envelope, &mut envelope.body_strings.len()).unwrap();
    assert_eq!(forest.len(), 3);
    assert_eq!(forest.root(0), Ok(RootView::Expression(0)));
    let NodeView::And(children) = forest.node(0).unwrap() else {
        panic!("expected and");
    };
    assert!(children.eq([1, 3]));
    assert!(matches!(forest.node(1).unwrap(), NodeView::Not(2)));
    assert!(matches!(forest.node(2).unwrap(), NodeView::Call(0)));
    assert_eq!(forest.call(0).unwrap().function, "否定");

    let NodeView::Or(children) = forest.node(3).unwrap() else {
        panic!("expected or");
    };
    assert!(children.eq([4, 5]));
    assert!(matches!(forest.node(4).unwrap(), NodeView::Call(1)));
    let check = forest.call(1).unwrap();
    assert_eq!(check.function, "条件.check");
    assert!(ptr::eq(
        check.function.as_ptr(),
        envelope.body_strings["否定".len()..].as_ptr()
    ));
    let args = check.args.iter().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(
        args,
        [
            ArgumentView::Identifier("Cafe\u{301}"),
            ArgumentView::Value(ScalarView::String("応答")),
            ArgumentView::Value(ScalarView::Integer(i64::MIN)),
            ArgumentView::Value(ScalarView::Float(-0.0)),
            ArgumentView::Value(ScalarView::Boolean(true)),
        ]
    );
    let ArgumentView::Value(ScalarView::String(answer)) = args[1] else {
        panic!("expected string");
    };
    let answer_offset = "否定条件.checkCafe\u{301}".len();
    assert!(ptr::eq(
        answer.as_ptr(),
        envelope.body_strings[answer_offset..].as_ptr()
    ));
    assert!(
        matches!(args[3], ArgumentView::Value(ScalarView::Float(value)) if value.is_sign_negative())
    );
    assert!(matches!(forest.node(5).unwrap(), NodeView::Call(2)));
    assert_eq!(forest.call(2).unwrap().function, "elsewhere");

    assert_eq!(forest.root(1), Ok(RootView::DirectCall(3)));
    let scrutinee = forest.call(3).unwrap();
    assert_eq!(scrutinee.function, "選択");
    assert!(
        scrutinee
            .args
            .iter()
            .eq([Ok(ArgumentView::Identifier("変数"))])
    );
    assert_eq!(forest.root(2), Ok(RootView::Expression(6)));
    assert!(matches!(forest.node(6).unwrap(), NodeView::Call(4)));
    assert_eq!(forest.call(4).unwrap().function, "last");
    assert_eq!(forest.call(4).unwrap().args.iter().len(), 0);
    assert_eq!(forest.root(3), Err(ConditionError::Root));
    assert_eq!(forest.node(7).unwrap_err(), ConditionError::Node);
    assert_eq!(forest.call(5).unwrap_err(), ConditionError::Call);
}

#[test]
fn accepts_empty_and_direct_only_forests() {
    let direct = call("only", vec![]);
    for roots in [&[][..], &[Root::DirectCall(&direct)][..]] {
        let bytes = fixture(roots);
        let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
        let forest = Conditions::read(&envelope, &mut envelope.body_strings.len()).unwrap();
        assert_eq!(forest.len() as usize, roots.len());
        assert_eq!(forest.node(0).unwrap_err(), ConditionError::Node);
    }
}

#[test]
fn rejects_noncanonical_forest_rows() {
    let first = Expr::And(vec![Expr::Not(Box::new(leaf("a"))), leaf("b")]);
    let second = leaf("c");
    let direct = call("d", vec![]);
    let bytes = fixture(&[
        Root::Expression(&first),
        Root::Expression(&second),
        Root::DirectCall(&direct),
    ]);
    for (table, offset, value, error) in [
        (ROOT_TABLE, 0, 3, ConditionError::Root),
        (ROOT_TABLE, 4, 1, ConditionError::Root),
        (ROOT_TABLE, 12, 0, ConditionError::Root),
        (ROOT_TABLE, 20, 2, ConditionError::Call),
        (NODE_TABLE, 0, 5, ConditionError::Node),
        (NODE_TABLE, 4, 0, ConditionError::Node),
        (NODE_TABLE, 4, u32::MAX, ConditionError::Node),
        (NODE_TABLE, 8, 0, ConditionError::Node),
        (NODE_TABLE, 8, 1, ConditionError::Node),
        (NODE_TABLE, 8, 3, ConditionError::Node),
        (NODE_TABLE, 16, 5, ConditionError::Node),
        (NODE_TABLE, 20, 2, ConditionError::Node),
        (NODE_TABLE, 28, 2, ConditionError::Node),
        (NODE_TABLE, 28, 4, ConditionError::Node),
        (NODE_TABLE, 44, 0, ConditionError::Call),
        (NODE_TABLE, 44, u32::MAX, ConditionError::Call),
        (NODE_TABLE, 56, 3, ConditionError::Call),
    ] {
        let mut changed = bytes.clone();
        set_word(&mut changed, table, offset, value);
        assert_eq!(
            read_error(&changed),
            error,
            "table {table}, offset {offset}, value {value}"
        );
    }

    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let mut tables = [ROOT_TABLE, NODE_TABLE, CALL_TABLE, ARGUMENT_TABLE]
        .map(|ordinal| envelope.table(ordinal).unwrap().rows.to_vec());
    tables[0].truncate(16);
    assert_eq!(
        read_error(&pack(&tables, envelope.body_strings)),
        ConditionError::Root
    );
    tables[0].truncate(8);
    tables[2].truncate(32);
    assert_eq!(
        read_error(&pack(&tables, envelope.body_strings)),
        ConditionError::Root
    );
}

#[test]
fn rejects_bad_call_references_and_argument_partitions() {
    let a = call("語", vec![Arg::Value(ScalarValue::from("long"))]);
    let b = call("b", vec![Arg::Identifier("arg".into())]);
    let bytes = fixture(&[Root::DirectCall(&a), Root::DirectCall(&b)]);
    let pool = word(&bytes, 20).unwrap();
    let argument = table_start(&bytes, ARGUMENT_TABLE);
    let arg_string = word(&bytes, argument + 4).unwrap();
    for (table, offset, value, error) in [
        (CALL_TABLE, 0, u32::MAX, ConditionError::Function),
        (CALL_TABLE, 0, pool + 1, ConditionError::Function),
        (CALL_TABLE, 4, 0, ConditionError::Function),
        (CALL_TABLE, 8, 1, ConditionError::ArgumentRange),
        (CALL_TABLE, 12, 0, ConditionError::ArgumentRange),
        (CALL_TABLE, 24, 0, ConditionError::ArgumentRange),
        (CALL_TABLE, 28, 0, ConditionError::ArgumentRange),
        (CALL_TABLE, 28, u32::MAX, ConditionError::ArgumentRange),
        (
            ARGUMENT_TABLE,
            0,
            99,
            ConditionError::Argument(ArgumentError::Scalar(ScalarError::Tag)),
        ),
    ] {
        let mut changed = bytes.clone();
        set_word(&mut changed, table, offset, value);
        assert_eq!(
            read_error(&changed),
            error,
            "table {table}, offset {offset}, value {value}"
        );
    }
    let mut aliased = bytes;
    set_word(&mut aliased, CALL_TABLE, 0, arg_string);
    set_word(&mut aliased, CALL_TABLE, 4, 4);
    assert_eq!(read_error(&aliased), ConditionError::StringBudget);
}

#[test]
fn handles_depth_limit_and_broad_groups() {
    let mut deep = leaf("deep");
    for _ in 0..MAX_COMPILED_CONDITION_DEPTH {
        deep = Expr::Not(Box::new(deep));
    }
    let broad = Expr::Or((0..4096).map(|_| leaf("wide")).collect());
    let bytes = fixture(&[Root::Expression(&deep), Root::Expression(&broad)]);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let forest = Conditions::read(&envelope, &mut envelope.body_strings.len()).unwrap();
    let mut node = 0;
    for _ in 0..MAX_COMPILED_CONDITION_DEPTH {
        let NodeView::Not(child) = forest.node(node).unwrap() else {
            panic!("expected not");
        };
        node = child;
    }
    assert!(matches!(forest.node(node).unwrap(), NodeView::Call(0)));
    let NodeView::Or(children) = forest.node(node + 1).unwrap() else {
        panic!("expected or");
    };
    assert!(children.eq(node + 2..node + 2 + 4096));

    let mut too_deep = bytes;
    // Repurpose the second root's first leaf as the end of an over-depth chain.
    let leaf_ordinal = node + 2;
    for ordinal in 0..leaf_ordinal {
        set_word(
            &mut too_deep,
            NODE_TABLE,
            ordinal as usize * 12 + 4,
            leaf_ordinal + 1,
        );
    }
    for ordinal in [node, node + 1] {
        set_word(&mut too_deep, NODE_TABLE, ordinal as usize * 12, 3);
        set_word(&mut too_deep, NODE_TABLE, ordinal as usize * 12 + 8, 1);
    }
    assert_eq!(read_error(&too_deep), ConditionError::Depth);

    let deeper = Expr::Not(Box::new(deep));
    assert_eq!(
        table_byte_lengths(&[Root::Expression(&deeper)]),
        Err(ConditionError::Depth)
    );
    assert_eq!(
        encode(&[Root::Expression(&deeper)], &mut String::new(), 0),
        Err(ConditionError::Depth)
    );
}

#[test]
fn rejects_invalid_input_and_rolls_back_pool_after_late_errors() {
    let first = leaf("first");
    for (bad, error) in [
        (call("two words", vec![]), ConditionError::Function),
        (
            call("second", vec![Arg::Identifier("1bad".into())]),
            ConditionError::Argument(ArgumentError::Identifier),
        ),
        (
            call(
                "second",
                vec![Arg::Value(ScalarValue::Float(f64::INFINITY))],
            ),
            ConditionError::Argument(ArgumentError::Scalar(ScalarError::Float)),
        ),
    ] {
        let mut pool = String::from("prefix");
        assert_eq!(
            encode(
                &[Root::Expression(&first), Root::DirectCall(&bad)],
                &mut pool,
                0
            ),
            Err(error)
        );
        assert_eq!(pool, "prefix");
    }

    for empty in [Expr::And(vec![]), Expr::Or(vec![])] {
        assert_eq!(
            table_byte_lengths(&[Root::Expression(&empty)]),
            Err(ConditionError::Node)
        );
    }
    let mut pool = String::from("prefix");
    let second = call("second", vec![]);
    assert_eq!(
        encode(
            &[Root::Expression(&first), Root::DirectCall(&second)],
            &mut pool,
            u32::MAX - 11
        ),
        Err(ConditionError::Envelope(EnvelopeError::Size))
    );
    assert_eq!(pool, "prefix");
}
