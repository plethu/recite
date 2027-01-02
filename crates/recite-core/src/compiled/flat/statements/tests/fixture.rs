use super::super::super::schema::place;
use super::super::super::strings::StringBudget;
use crate::compiled::CompiledDialogue;
use crate::compiled::flat::tests::encode::encode_condition;
use crate::compiled::flat::tests::encode::encode_statements as encode;
use crate::compiled::flat::tests::packing::{body_pool_offset, place_rows};

use super::super::super::tests::packing::{schema_prefix, write_fixture};
use super::super::super::{Envelope, condition, text_rows, wire_size};
use super::super::{
    ARM_TABLE, ReferencedCounts, STATEMENT_TABLE, StatementRows, condition_roots,
    table_byte_lengths,
};

const SCHEMA: [u32; ARM_TABLE + 1] = schema_prefix();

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
        place(
            &mut lengths,
            condition::ROOT_TABLE,
            condition::table_byte_lengths(roots).unwrap(),
        );
        place(
            &mut lengths,
            STATEMENT_TABLE,
            table_byte_lengths(dialogue.statements.len(), dialogue.match_arms.len()).unwrap(),
        );
        let offset = body_pool_offset(&SCHEMA, &lengths).unwrap();
        let mut pool = String::new();
        let condition_rows = encode_condition(roots, &mut pool, offset).unwrap();
        let prefix = pool.len();
        let rows = encode(dialogue, consumed, &mut pool, offset).unwrap();
        let mut tables: [&[u8]; SCHEMA.len()] = [&[]; SCHEMA.len()];
        place_rows(&mut tables, condition::ROOT_TABLE, &condition_rows);
        place_rows(&mut tables, STATEMENT_TABLE, &rows);
        Self {
            bytes: write_fixture(&SCHEMA, lengths, tables, &pool),
            consumed,
            budget: pool.len() - prefix,
        }
    }

    pub(super) fn read<'a, T>(
        &'a self,
        dialogue: &CompiledDialogue,
        budget: &mut StringBudget,
        inspect: impl FnOnce(StatementRows<'a>, &condition::Conditions<'a>, &Envelope<'a>) -> T,
    ) -> super::super::Result<T> {
        let envelope = Envelope::read(&self.bytes, &SCHEMA).unwrap();
        let conditions =
            condition::Conditions::read(&envelope, &mut envelope.string_budget()).unwrap();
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
