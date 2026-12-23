use recite_core::{StableId, StatementHeader};

use super::{FixtureGenerator, append_line};
use crate::config::FixtureError;
use crate::content::GeneratedText;
use crate::numbers::{BlockNumber, ShardNumber, SpeakerNumber};

const END_TARGET: &str = recite_core::ast::END_DIVERT_TARGET;

impl FixtureGenerator {
    pub(super) fn emit_sources(&mut self) -> Result<(), FixtureError> {
        let blocks_per_shard = self.profile.blocks.div_ceil(self.profile.shards);
        let mut blocks = BlockNumber::all(self.profile.blocks).peekable();
        while let Some(first) = blocks.peek() {
            let shard = first.shard(blocks_per_shard);
            let mut source = String::new();
            while let Some(block) = blocks.next_if(|block| block.shard(blocks_per_shard) == shard) {
                self.emit_block(block, &mut source)?;
            }
            self.insert_text(format!("src/shard-{shard:03}.recite"), source);
        }
        Ok(())
    }

    fn emit_block(&mut self, block: BlockNumber, source: &mut String) -> Result<(), FixtureError> {
        let default = if block.index() == 0 { " default" } else { "" };
        let speaker = block.speaker();
        append_line(
            source,
            format_args!(
                ":: block_{block:05}{default} speaker=speaker_{speaker:02} tier=\"{}\"",
                self.profile.name
            ),
        );
        append_line(source, format_args!("# synthetic block {block:05}"));
        if block.index().is_multiple_of(5) {
            append_line(source, format_args!("! immediate play_sfx(ping)"));
        }
        if block.index().is_multiple_of(7) {
            append_line(
                source,
                format_args!("! deferred advance_thread(main, active)"),
            );
        }
        if block.index() == 0 {
            append_line(
                source,
                format_args!("! blocking advance_thread(main, active)"),
            );
        }
        let lines = self.block_line_count(block);
        for line in 0..lines {
            if line == 0 && self.uses_relationship_match(block) {
                append_line(
                    source,
                    format_args!(":match relationship(actor_a=speaker_00, actor_b=speaker_01)"),
                );
                append_line(source, format_args!("  :case active"));
                self.emit_line(block, line, speaker, 4, source)?;
                // The schema enum declares more variants than `active`, and a
                // match must cover each one or end with a wildcard arm.
                append_line(source, format_args!("  :case _"));
            } else {
                self.emit_line(block, line, speaker, 0, source)?;
            }
        }
        append_line(
            source,
            format_args!("-> {}\n", self.block_fallthrough_target(block)),
        );
        Ok(())
    }
    fn emit_line(
        &self,
        block: BlockNumber,
        line: u32,
        speaker: SpeakerNumber,
        indent: usize,
        source: &mut String,
    ) -> Result<(), FixtureError> {
        let prefix = " ".repeat(indent);
        let body_prefix = " ".repeat(indent + 2);
        let header = StatementHeader::line()
            .field("speaker", format_args!("speaker_{speaker:02}"))
            .field("portrait", format_args!("\"portrait_{speaker:02}\""))
            .id(&self.entry_id(EntryKind::Line, block, line)?);
        append_line(source, format_args!("{prefix}{header}"));
        append_line(
            source,
            format_args!("{body_prefix}{}", self.entry_text("line", block, line)),
        );
        if line == 0 && self.block_has_choices(block) {
            self.emit_choices(block, indent + 2, source)?;
        }
        Ok(())
    }
    fn emit_choices(
        &self,
        block: BlockNumber,
        indent: usize,
        source: &mut String,
    ) -> Result<(), FixtureError> {
        let choice_prefix = " ".repeat(indent);
        let body_prefix = " ".repeat(indent + 2);
        for choice in 0..self.block_choice_count(block) {
            let target = self.choice_target(block, choice);
            let mut header = StatementHeader::choice().field("sfx", "chime");
            if self.choice_conditions_enabled(block) {
                header = if choice % 2 == 0 {
                    header.field(
                        "requires",
                        format_args!("(flag(\"flag_{:02}\"))", block.index() % 64),
                    )
                } else {
                    header.field("requires", "(counter_gte(\"counter_00\", 2))")
                };
            }
            let header = header.id(&self.entry_id(EntryKind::Choice, block, choice)?);
            append_line(source, format_args!("{choice_prefix}{header}"));
            append_line(
                source,
                format_args!("{body_prefix}{}", self.entry_text("choice", block, choice)),
            );
            append_line(source, format_args!("{body_prefix}-> {target}"));
        }
        Ok(())
    }
    pub(super) fn block_line_count(&self, block: BlockNumber) -> u32 {
        distributed_count(self.profile.lines, self.profile.blocks, block.index())
    }

    fn block_choice_count(&self, block: BlockNumber) -> u32 {
        if !self.block_has_choices(block) {
            return 0;
        }

        distributed_count(
            self.profile.choices,
            self.choice_block_count(),
            self.choice_block_index(block),
        )
    }

    pub(super) fn block_has_choices(&self, block: BlockNumber) -> bool {
        block.index().is_multiple_of(2)
    }

    fn choice_block_count(&self) -> u32 {
        self.profile.blocks.div_ceil(2)
    }

    fn choice_block_index(&self, block: BlockNumber) -> u32 {
        block.index() / 2
    }

    fn choice_conditions_enabled(&self, block: BlockNumber) -> bool {
        block.index().is_multiple_of(4)
    }

    fn uses_relationship_match(&self, block: BlockNumber) -> bool {
        block.index().is_multiple_of(3)
    }

    fn choice_target(&self, block: BlockNumber, choice_index: u32) -> String {
        let offset = if choice_index == 0 {
            1
        } else {
            (choice_index % 3) + 1
        };
        self.reference_after(block, offset)
    }

    fn block_fallthrough_target(&self, block: BlockNumber) -> String {
        if self.block_has_choices(block) {
            return END_TARGET.to_owned();
        }

        self.reference_after(block, 1)
    }

    /// The target `offset` blocks after `block`, or the end past the last one.
    fn reference_after(&self, block: BlockNumber, offset: u32) -> String {
        block.after(offset, self.profile.blocks).map_or_else(
            || END_TARGET.to_owned(),
            |target| self.reference_to_block(block, target),
        )
    }

    fn reference_to_block(&self, source_block: BlockNumber, target_block: BlockNumber) -> String {
        let source_shard = self.shard_for_block(source_block);
        let target_shard = self.shard_for_block(target_block);
        if source_shard == target_shard {
            format!("block_{target_block:05}")
        } else {
            format!("src/shard-{target_shard:03}.recite::block_{target_block:05}")
        }
    }

    fn shard_for_block(&self, block: BlockNumber) -> ShardNumber {
        let blocks_per_shard = self.profile.blocks.div_ceil(self.profile.shards);
        block.shard(blocks_per_shard)
    }

    fn entry_text(&self, kind: &str, block: BlockNumber, index: u32) -> String {
        GeneratedText::new(self.profile.seed, self.profile.entry_word_count())
            .entry(kind, block, index)
    }

    pub(super) fn for_each_entry(
        &self,
        mut emit: impl FnMut(&str, StableId, String),
    ) -> Result<(), FixtureError> {
        for block in BlockNumber::all(self.profile.blocks) {
            for line in 0..self.block_line_count(block) {
                emit(
                    "line",
                    self.entry_id(EntryKind::Line, block, line)?,
                    self.entry_text("line", block, line),
                );
                if line == 0 && self.block_has_choices(block) {
                    for choice in 0..self.block_choice_count(block) {
                        emit(
                            "choice",
                            self.entry_id(EntryKind::Choice, block, choice)?,
                            self.entry_text("choice", block, choice),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Generated corpora use their readable entry names as stable IDs.
    pub(super) fn entry_id(
        &self,
        kind: EntryKind,
        block: BlockNumber,
        index: u32,
    ) -> Result<StableId, FixtureError> {
        let name = match kind {
            EntryKind::Line => format!("line_{block:05}_{index:03}"),
            EntryKind::Choice => format!("choice_{block:05}_{index:03}"),
        };
        StableId::new(name).map_err(FixtureError::InvalidStableId)
    }
}

#[derive(Clone, Copy)]
pub(super) enum EntryKind {
    Line,
    Choice,
}

fn distributed_count(total: u32, buckets: u32, index: u32) -> u32 {
    let base = total / buckets;
    let remainder = total % buckets;
    base + u32::from(index < remainder)
}
