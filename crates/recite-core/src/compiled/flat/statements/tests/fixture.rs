use crate::ast::EffectMode;
use crate::compiled::{
    BlockIndex, ChoiceIndex, ChoiceRange, CompiledConditionCall, CompiledConditionExpression,
    CompiledDialogue, CompiledDialoguePayload, CompiledDivertTarget, CompiledEffect,
    CompiledMatchArm, CompiledMatchPattern, CompiledStatement, CompiledStatementKind, EffectIndex,
    LineIndex, MatchArmIndex, MatchArmRange, SourceMapIndex, StatementIndex, StatementRange,
};

use super::super::super::{Envelope, body_pool_offset, condition, text_rows, wire_size, write};
use super::super::{
    ARM_TABLE, ReferencedCounts, STATEMENT_TABLE, StatementRows, WIDTHS, condition_roots, encode,
    table_byte_lengths,
};

const ROOT_TABLE: usize = condition::ARGUMENT_TABLE + 1 - condition::CONDITION_WIDTHS.len();
const SCHEMA: [u32; ARM_TABLE + 1] = {
    let mut widths = [4; ARM_TABLE + 1];
    let mut i = 0;
    while i < condition::CONDITION_WIDTHS.len() {
        widths[ROOT_TABLE + i] = condition::CONDITION_WIDTHS[i];
        i += 1;
    }
    widths[STATEMENT_TABLE] = WIDTHS[0];
    widths[ARM_TABLE] = WIDTHS[1];
    widths
};

pub(super) fn range(start: u32, len: u32) -> StatementRange {
    StatementRange::new(StatementIndex::new(start), len)
}

pub(super) fn arms(start: u32, len: u32) -> MatchArmRange {
    MatchArmRange::new(MatchArmIndex::new(start), len)
}

pub(super) fn call(name: &str) -> CompiledConditionCall {
    CompiledConditionCall {
        function: name.into(),
        args: vec![],
    }
}

pub(super) fn statement(kind: CompiledStatementKind) -> CompiledStatement {
    CompiledStatement {
        kind,
        source_map: SourceMapIndex::new(0),
    }
}

pub(super) fn matched(range: MatchArmRange) -> CompiledStatementKind {
    CompiledStatementKind::Match {
        scrutinee: call("match_state"),
        arms: range,
    }
}

pub(super) fn arm(pattern: CompiledMatchPattern, statements: StatementRange) -> CompiledMatchArm {
    CompiledMatchArm {
        pattern,
        statements,
        source_map: SourceMapIndex::new(1),
    }
}

pub(super) fn payload() -> CompiledDialoguePayload {
    use CompiledStatementKind::{Divert, Effect, End, If, Line, Prompt};

    let mut payload = text_rows::tests::fixture::payload();
    payload.blocks[0].statements = range(0, 4);
    payload.effects.push(CompiledEffect {
        id: "tap".try_into().unwrap(),
        mode: EffectMode::Deferred,
        function: "tap".into(),
        args: vec![],
        source_map: SourceMapIndex::new(0),
    });
    payload.statements = [
        If {
            condition: CompiledConditionExpression::Call(call("is_open")),
            then_statements: range(4, 1),
            else_statements: range(5, 1),
        },
        matched(arms(0, 3)),
        Prompt {
            line: Some(LineIndex::new(1)),
            choices: ChoiceRange::new(ChoiceIndex::new(1), 2),
        },
        Divert(CompiledDivertTarget::Block(BlockIndex::new(0))),
        Line(LineIndex::new(0)),
        Effect(EffectIndex::new(0)),
        Divert(CompiledDivertTarget::End),
        End,
        Prompt {
            line: None,
            choices: ChoiceRange::new(ChoiceIndex::new(0), 1),
        },
        If {
            condition: CompiledConditionExpression::Call(call("can_leave")),
            then_statements: range(11, 1),
            else_statements: range(0, 0),
        },
        matched(arms(3, 1)),
        End,
        End,
    ]
    .map(statement)
    .into();
    payload.match_arms = [
        arm(CompiledMatchPattern::Variant("鍵".into()), range(6, 1)),
        arm(CompiledMatchPattern::Wildcard, range(7, 1)),
        arm(CompiledMatchPattern::Variant(String::new()), range(0, 0)),
        arm(CompiledMatchPattern::Wildcard, range(12, 1)),
        arm(
            CompiledMatchPattern::Variant(" orphan ".into()),
            range(0, 2),
        ),
    ]
    .into();
    payload
}

pub(super) struct Asset {
    pub(super) bytes: Vec<u8>,
    pub(super) consumed: u32,
    pub(super) budget: usize,
}

impl Asset {
    pub(super) fn new(dialogue: &CompiledDialogue) -> Self {
        let prefix = text_rows::condition_roots(&dialogue.choices);
        let consumed = wire_size(prefix.count()).unwrap();
        let roots: Vec<_> = text_rows::condition_roots(&dialogue.choices)
            .chain(condition_roots(&dialogue.statements))
            .collect();
        Self::pack(dialogue, &roots, consumed)
    }

    pub(super) fn pack(
        dialogue: &CompiledDialogue,
        roots: &[condition::Root<'_>],
        consumed: u32,
    ) -> Self {
        let mut lengths = [0; SCHEMA.len()];
        lengths[ROOT_TABLE..=condition::ARGUMENT_TABLE]
            .copy_from_slice(&condition::table_byte_lengths(roots).unwrap());
        lengths[STATEMENT_TABLE..].copy_from_slice(
            &table_byte_lengths(dialogue.statements.len(), dialogue.match_arms.len()).unwrap(),
        );
        let offset = body_pool_offset(&SCHEMA, &lengths).unwrap();
        let mut pool = String::new();
        let condition_rows = condition::encode(roots, &mut pool, offset).unwrap();
        let prefix = pool.len();
        let rows = encode(dialogue, consumed, &mut pool, offset).unwrap();
        let mut tables: [&[u8]; SCHEMA.len()] = [&[]; SCHEMA.len()];
        tables[ROOT_TABLE..=condition::ARGUMENT_TABLE]
            .copy_from_slice(&condition_rows.each_ref().map(Vec::as_slice));
        tables[STATEMENT_TABLE..].copy_from_slice(&rows.each_ref().map(Vec::as_slice));
        assert_eq!(tables.map(<[u8]>::len), lengths);
        Self {
            bytes: write(&SCHEMA, &tables, &pool, "").unwrap(),
            consumed,
            budget: pool.len() - prefix,
        }
    }

    pub(super) fn read<'a, T>(
        &'a self,
        dialogue: &CompiledDialogue,
        budget: &mut usize,
        inspect: impl FnOnce(StatementRows<'a, '_>, &condition::Conditions<'a, '_>, &Envelope<'a>) -> T,
    ) -> super::super::Result<T> {
        let envelope = Envelope::read(&self.bytes, &SCHEMA).unwrap();
        let conditions = condition::Conditions::read(&envelope).unwrap();
        let counts = ReferencedCounts {
            blocks: wire_size(dialogue.blocks.len()).unwrap(),
            lines: wire_size(dialogue.lines.len()).unwrap(),
            choices: wire_size(dialogue.choices.len()).unwrap(),
            effects: wire_size(dialogue.effects.len()).unwrap(),
            source_maps: wire_size(dialogue.source_maps.len()).unwrap(),
        };
        let rows = StatementRows::read(
            &envelope,
            counts,
            |index| {
                dialogue
                    .blocks
                    .get(index.as_u32() as usize)
                    .map(|block| block.statements)
            },
            &conditions,
            self.consumed,
            budget,
        )?;
        Ok(inspect(rows, &conditions, &envelope))
    }
}
