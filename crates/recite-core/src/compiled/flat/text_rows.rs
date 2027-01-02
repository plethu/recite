use crate::compiled::{
    ChoiceIndex, CompiledDivertTarget, LineIndex, MetadataRange, SourceMapIndex,
};

use super::availability_reason::AvailabilityReasons;
use super::condition::{Conditions, RootView};
use super::interpolation::{InterpolationError, RowCounts};
use super::lookup::{
    CHOICE_LOOKUP_TABLE, LINE_LOOKUP_TABLE, Lookup, LookupError, LookupRows, validate_disjoint_ids,
};
use super::strings::charge_string;
use super::{Envelope, EnvelopeError, add_size};

mod encode;
mod row;

#[cfg(test)]
pub(super) mod tests;

pub(super) use encode::{condition_roots, encode, table_byte_lengths};
use row::Rows;
pub(super) use row::{CHOICE_TABLE, ChoiceView, EchoView, LINE_TABLE, LineView, TEXT_ROW_WIDTHS};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TextRowError {
    Table,
    Flags,
    String,
    StringBudget,
    Id,
    Speaker,
    SourceMap,
    Metadata,
    Condition,
    Reason,
    Target,
    Echo,
    Interpolation(InterpolationError),
    Lookup(LookupError),
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for TextRowError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

impl From<LookupError> for TextRowError {
    fn from(error: LookupError) -> Self {
        Self::Lookup(error)
    }
}

type Result<T> = std::result::Result<T, TextRowError>;

#[derive(Clone, Copy)]
pub(super) struct ReferencedCounts {
    pub(super) blocks: u32,
    pub(super) speakers: u32,
    pub(super) metadata: u32,
    pub(super) source_maps: u32,
}

#[derive(Debug)]
pub(super) struct LineChoiceRows<'a, 'envelope> {
    rows: Rows<'a, 'envelope>,
    line_lookup: Lookup<'a, 'envelope>,
    choice_lookup: Lookup<'a, 'envelope>,
    consumed_roots: u32,
}

impl<'a, 'envelope> LineChoiceRows<'a, 'envelope> {
    pub(super) fn read(
        envelope: &'envelope Envelope<'a>,
        counts: ReferencedCounts,
        conditions: &Conditions<'a, 'envelope>,
        reasons: &AvailabilityReasons<'a, 'envelope>,
        remaining: &mut usize,
    ) -> Result<Self> {
        let mut budget = *remaining;
        let rows = Rows::read(envelope, &mut budget)?;
        let RowCounts { lines, choices } = rows.counts();
        let line_lookup = LookupRows::read(envelope, LINE_LOOKUP_TABLE, lines, &mut budget)?;
        let choice_lookup = LookupRows::read(envelope, CHOICE_LOOKUP_TABLE, choices, &mut budget)?;
        let consumed_roots = rows.validate(counts, conditions, &mut budget)?;
        let line_lookup = line_lookup.validate(|ordinal| rows.line_id(ordinal))?;
        let choice_lookup = choice_lookup.validate(|ordinal| rows.choice_id(ordinal))?;
        validate_disjoint_ids(&line_lookup, &choice_lookup)?;

        for ordinal in 0..choices {
            let choice = rows.choice(ordinal)?;
            if let EchoView::ExplicitLine(id) = choice.echo
                && line_lookup.find(id).is_none()
            {
                return Err(TextRowError::Echo);
            }
            if let Some(id) = choice.availability_reason_override
                && reasons.find_reason(id).is_none()
            {
                return Err(TextRowError::Reason);
            }
        }
        *remaining = budget;
        Ok(Self {
            rows,
            line_lookup,
            choice_lookup,
            consumed_roots,
        })
    }

    pub(super) fn counts(&self) -> RowCounts {
        self.rows.counts()
    }

    pub(super) fn line_lookup(&self) -> &Lookup<'a, 'envelope> {
        &self.line_lookup
    }

    pub(super) fn choice_lookup(&self) -> &Lookup<'a, 'envelope> {
        &self.choice_lookup
    }

    pub(super) fn consumed_roots(&self) -> u32 {
        self.consumed_roots
    }

    pub(super) fn line(&self, index: LineIndex) -> Option<LineView<'a>> {
        self.rows.line(index.as_u32()).ok()
    }

    pub(super) fn choice(&self, index: ChoiceIndex) -> Option<ChoiceView<'a>> {
        self.rows.choice(index.as_u32()).ok()
    }
}

impl Rows<'_, '_> {
    fn validate(
        &self,
        counts: ReferencedCounts,
        conditions: &Conditions<'_, '_>,
        remaining: &mut usize,
    ) -> Result<u32> {
        let RowCounts { lines, choices } = self.counts();
        for ordinal in 0..lines {
            let line = self.line(ordinal)?;
            validate_common(line.id, line.metadata, line.source_map, counts, remaining)?;
            if line
                .speaker
                .is_some_and(|speaker| speaker.as_u32() >= counts.speakers)
            {
                return Err(TextRowError::Speaker);
            }
        }
        let mut next_root = 0;
        for ordinal in 0..choices {
            let choice = self.choice(ordinal)?;
            validate_common(
                choice.id,
                choice.metadata,
                choice.source_map,
                counts,
                remaining,
            )?;
            for text in [
                choice.availability_requirement_source_text,
                choice.availability_reason_override,
                match choice.echo {
                    EchoView::ExplicitLine(id) => Some(id),
                    EchoView::None | EchoView::SelectedText => None,
                },
            ]
            .into_iter()
            .flatten()
            {
                charge(text, remaining)?;
            }
            if let CompiledDivertTarget::Block(block) = choice.target
                && block.as_u32() >= counts.blocks
            {
                return Err(TextRowError::Target);
            }
            if let Some(root) = choice.availability_requirement {
                if root != next_root
                    || !matches!(conditions.root(root), Ok(RootView::Expression(_)))
                {
                    return Err(TextRowError::Condition);
                }
                next_root = add_size(next_root, 1)?;
            }
        }
        Ok(next_root)
    }
}

fn validate_common(
    id: &str,
    metadata: MetadataRange,
    source_map: SourceMapIndex,
    counts: ReferencedCounts,
    remaining: &mut usize,
) -> Result<()> {
    charge(id, remaining)?;
    if id.trim().is_empty() {
        return Err(TextRowError::Id);
    }
    if source_map.as_u32() >= counts.source_maps {
        return Err(TextRowError::SourceMap);
    }
    let end = metadata.start.as_u32().checked_add(metadata.len);
    if end.is_none_or(|end| end > counts.metadata) {
        return Err(TextRowError::Metadata);
    }
    Ok(())
}

fn charge(text: &str, remaining: &mut usize) -> Result<()> {
    charge_string(text, remaining).ok_or(TextRowError::StringBudget)
}
