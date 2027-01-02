//! Revision-independent digests of compiled dialogue structure.
//!
//! Table indices, source maps and positional effect IDs change whenever any
//! file in the project is edited, so they never enter these digests. Blocks,
//! lines and choices are referenced by their authored IDs instead.

use recite_core::compiled::{
    BlockIndex, CompiledDivertTarget, MetadataRange, SpeakerIndex, StatementRange,
    views::{
        BlockView, ChoiceView, EchoView, LineView, MatchPatternView, MetadataValueView,
        StatementKindView,
    },
};

use crate::DialogueError;
use crate::traversal::AssetView;

mod encoding;

use encoding::{
    Encoding, write_bindings, write_interpolation_mode, write_len, write_optional_str,
    write_scalar, write_str, write_tag, write_u32,
};
pub(crate) use encoding::{arguments_digest, call_digest, condition_digest};

pub(crate) const DIGEST_LEN: usize = blake3::OUT_LEN;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Digest([u8; DIGEST_LEN]);

impl Digest {
    pub(crate) const fn as_bytes(&self) -> &[u8; DIGEST_LEN] {
        &self.0
    }
}

/// Content and structure digests of one block.
///
/// `structure` covers control flow, conditions, effects, divert targets and
/// the stable IDs of lines and choices. `content` additionally covers text,
/// interpolation bindings, speakers and metadata, so equal structure with a
/// different content digest means only presentation changed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BlockDigests {
    pub(crate) content: Digest,
    pub(crate) structure: Digest,
}

/// The last block's digests, so saving or resuming at many points of one block computes them
/// once.
#[derive(Default)]
pub(crate) struct DigestCache(Option<(BlockIndex, BlockDigests)>);

impl DigestCache {
    pub(crate) fn get(
        &mut self,
        asset: AssetView<'_>,
        index: BlockIndex,
    ) -> Result<BlockDigests, DialogueError> {
        if let Some((cached, digests)) = self.0
            && cached == index
        {
            return Ok(digests);
        }
        let digests = block_digests(asset, &asset.block_at(index)?)?;
        self.0 = Some((index, digests));
        Ok(digests)
    }
}

fn block_digests(
    asset: AssetView<'_>,
    block: &BlockView<'_>,
) -> Result<BlockDigests, DialogueError> {
    let mut writer = BlockWriter {
        asset,
        content: Encoding::default(),
        structure: Encoding::default(),
    };
    writer.structural_tag(b"block");
    writer.structural_str(block.id);
    writer.speaker(block.default_speaker)?;
    writer.metadata(block.metadata)?;
    writer.statements(block.statements)?;
    Ok(BlockDigests {
        content: writer.content.digest(),
        structure: writer.structure.digest(),
    })
}

struct BlockWriter<'a> {
    asset: AssetView<'a>,
    content: Encoding,
    structure: Encoding,
}

impl BlockWriter<'_> {
    fn structural_tag(&mut self, tag: &[u8]) {
        write_tag(&mut self.structure, tag);
        write_tag(&mut self.content, tag);
    }

    fn structural_str(&mut self, value: &str) {
        write_str(&mut self.structure, value);
        write_str(&mut self.content, value);
    }

    fn structural_u32(&mut self, value: u32) {
        write_u32(&mut self.structure, value);
        write_u32(&mut self.content, value);
    }

    fn structural_digest(&mut self, digest: &Digest) {
        self.structure.update(digest.as_bytes());
        self.content.update(digest.as_bytes());
    }

    fn statements(&mut self, range: StatementRange) -> Result<(), DialogueError> {
        let statements = self.asset.statement_range(range)?;
        self.structural_tag(b"range");
        self.structural_u32(range.len);
        for index in statements {
            let statement = self.asset.statement_at(statement_index(index))?;
            self.statement(&statement.kind)?;
        }
        Ok(())
    }

    fn statement(&mut self, kind: &StatementKindView<'_>) -> Result<(), DialogueError> {
        match kind {
            StatementKindView::Line(line) => {
                self.structural_tag(b"line");
                self.line(self.asset.line_at(*line)?)?;
            }
            StatementKindView::Prompt { line, choices } => {
                self.structural_tag(b"prompt");
                match line {
                    Some(line) => {
                        self.structural_tag(b"some");
                        self.line(self.asset.line_at(*line)?)?;
                    }
                    None => self.structural_tag(b"none"),
                }
                let choices = self.asset.choices(*choices)?;
                self.structural_u32(u32::try_from(choices.len()).unwrap_or(u32::MAX));
                for choice in choices.iter() {
                    self.choice(&choice?)?;
                }
            }
            StatementKindView::Divert(target) => {
                self.structural_tag(b"divert");
                self.target(target)?;
            }
            StatementKindView::If {
                condition,
                then_statements,
                else_statements,
            } => {
                self.structural_tag(b"if");
                self.structural_digest(&condition_digest(*condition)?);
                self.statements(*then_statements)?;
                self.statements(*else_statements)?;
            }
            StatementKindView::Match { scrutinee, arms } => {
                self.structural_tag(b"match");
                self.structural_digest(&call_digest(scrutinee.function, scrutinee.args)?);
                let arms = self.asset.match_arms(*arms)?;
                self.structural_u32(u32::try_from(arms.len()).unwrap_or(u32::MAX));
                for arm in arms.iter() {
                    let arm = arm?;
                    match &arm.pattern {
                        MatchPatternView::Variant(variant) => {
                            self.structural_tag(b"variant");
                            self.structural_str(variant);
                        }
                        MatchPatternView::Wildcard => self.structural_tag(b"wildcard"),
                    }
                    self.statements(arm.statements)?;
                }
            }
            StatementKindView::Effect(effect) => {
                let effect = self.asset.effect_at(*effect)?;
                self.structural_tag(b"effect");
                // Saved digests hash the source spelling; renaming a mode is a
                // language change that also invalidates saved block digests.
                self.structural_tag(effect.mode.as_str().as_bytes());
                self.structural_str(effect.function);
                self.structural_digest(&arguments_digest(effect.args)?);
            }
            StatementKindView::End => self.structural_tag(b"end"),
        }
        Ok(())
    }

    fn line(&mut self, line: LineView<'_>) -> Result<(), DialogueError> {
        self.structural_str(line.id);
        write_str(&mut self.content, line.interpolation.singular.decoded);
        write_optional_str(&mut self.content, line.interpolation.plural_source_text);
        write_str(&mut self.content, line.interpolation.singular.authored);
        write_optional_str(
            &mut self.content,
            line.interpolation.authored_plural_source_text,
        );
        write_bindings(&mut self.content, line.interpolation.bindings)?;
        write_interpolation_mode(&mut self.content, line.interpolation.mode);
        self.speaker(line.speaker)?;
        self.metadata(line.metadata)
    }

    fn choice(&mut self, choice: &ChoiceView<'_>) -> Result<(), DialogueError> {
        self.structural_tag(b"choice");
        self.structural_str(choice.id);
        match choice.availability_requirement {
            Some(requirement) => {
                self.structural_tag(b"requires");
                self.structural_digest(&condition_digest(requirement)?);
            }
            None => self.structural_tag(b"always"),
        }
        match &choice.availability_reason_override {
            Some(reason) => {
                self.structural_tag(b"reason");
                self.structural_str(reason);
            }
            None => self.structural_tag(b"no-reason"),
        }
        self.target(&choice.target)?;
        match choice.echo {
            EchoView::None => self.structural_tag(b"echo-none"),
            EchoView::SelectedText => self.structural_tag(b"echo-selected"),
            EchoView::ExplicitLine(line) => {
                self.structural_tag(b"echo-line");
                self.structural_str(line);
            }
        }
        write_str(&mut self.content, choice.interpolation.singular.decoded);
        write_str(&mut self.content, choice.interpolation.singular.authored);
        write_optional_str(
            &mut self.content,
            choice.availability_requirement_source_text,
        );
        write_bindings(&mut self.content, choice.interpolation.bindings)?;
        write_interpolation_mode(&mut self.content, choice.interpolation.mode);
        self.metadata(choice.metadata)
    }

    fn target(&mut self, target: &CompiledDivertTarget) -> Result<(), DialogueError> {
        match target {
            CompiledDivertTarget::Block(block) => {
                let block = self.asset.block_at(*block)?;
                self.structural_tag(b"block");
                self.structural_str(block.id);
            }
            CompiledDivertTarget::End => self.structural_tag(b"end"),
        }
        Ok(())
    }

    fn speaker(&mut self, speaker: Option<SpeakerIndex>) -> Result<(), DialogueError> {
        match speaker {
            Some(speaker) => {
                let speaker = self.asset.speaker_at(speaker)?;
                write_tag(&mut self.content, b"speaker");
                write_str(&mut self.content, speaker);
            }
            None => write_tag(&mut self.content, b"no-speaker"),
        }
        Ok(())
    }

    fn metadata(&mut self, range: MetadataRange) -> Result<(), DialogueError> {
        let entries = self.asset.metadata_entries(range)?;
        write_len(&mut self.content, entries.len());
        for entry in entries.iter() {
            let entry = entry?;
            write_str(&mut self.content, entry.key);
            match entry.value {
                MetadataValueView::Scalar(value) => {
                    write_tag(&mut self.content, b"scalar");
                    write_scalar(&mut self.content, value);
                }
                MetadataValueView::Array(values) => {
                    write_tag(&mut self.content, b"array");
                    write_len(&mut self.content, values.len());
                    for value in values.iter() {
                        write_scalar(&mut self.content, value?);
                    }
                }
            }
        }
        Ok(())
    }
}

fn statement_index(index: usize) -> recite_core::compiled::StatementIndex {
    // Ranges were validated against the table, whose length fits in u32.
    recite_core::compiled::StatementIndex::new(u32::try_from(index).unwrap_or(u32::MAX))
}

pub(crate) const DIGEST_ALGORITHM: &str = "blake3";
