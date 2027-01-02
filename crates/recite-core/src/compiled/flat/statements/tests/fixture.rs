use crate::compiled::CompiledDialogue;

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
        inspect: impl FnOnce(StatementRows<'a>, &condition::Conditions<'a>, &Envelope<'a>) -> T,
    ) -> super::super::Result<T> {
        let envelope = Envelope::read(&self.bytes, &SCHEMA).unwrap();
        let conditions =
            condition::Conditions::read(&envelope, &mut envelope.body_strings.len()).unwrap();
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
