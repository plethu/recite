use std::ops::Range;

use crate::lexical::has_placeholder_shape;
use crate::text::visit_placeholders;

use super::condition::ARGUMENT_TABLE;
use super::lookup::{LOOKUP_WIDTH, Lookup, LookupError, LookupRows};
use super::scalar::{self, SCALAR_LEN, SCALAR_WIDTH, ScalarError, ScalarView};
use super::strings::{STRING_REF_LEN, charge_string};
use super::{Envelope, EnvelopeError, Table, index, word};

mod encode;
#[cfg(test)]
mod tests;

pub(super) use encode::{encode, table_byte_lengths};

const REASON_TABLE: usize = ARGUMENT_TABLE + 1;
const MAPPING_TABLE: usize = REASON_TABLE + 1;
const BINDING_TABLE: usize = MAPPING_TABLE + 1;
const REASON_LOOKUP_TABLE: usize = BINDING_TABLE + 1;
pub(super) const MAPPING_LOOKUP_TABLE: usize = REASON_LOOKUP_TABLE + 1;

const REASON_WIDTH: u32 = 16;
const MAPPING_WIDTH: u32 = 20;
const BINDING_WIDTH: u32 = 8 + SCALAR_WIDTH;
const CONDITION_ARG: u32 = 4;
pub(super) const AVAILABILITY_REASON_WIDTHS: [u32; 5] = [
    REASON_WIDTH,
    MAPPING_WIDTH,
    BINDING_WIDTH,
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum AvailabilityReasonError {
    Table,
    Id,
    Template,
    Function,
    ReasonReference,
    ArgumentRange,
    ArgumentName,
    ConditionArg,
    StringBudget,
    Lookup(LookupError),
    Scalar(ScalarError),
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for AvailabilityReasonError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug)]
pub(super) struct AvailabilityReasons<'a, 'envelope> {
    rows: Rows<'a, 'envelope>,
    reason_lookup: Lookup<'a, 'envelope>,
    mapping_lookup: Lookup<'a, 'envelope>,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct ReasonView<'a> {
    pub(super) id: &'a str,
    pub(super) template: &'a str,
}

#[derive(Debug)]
pub(super) struct MappingView<'a, 'envelope> {
    pub(super) function: &'a str,
    pub(super) reason: &'a str,
    pub(super) args: Bindings<'a, 'envelope>,
}

#[derive(Debug, PartialEq)]
pub(super) struct BindingView<'a> {
    pub(super) name: &'a str,
    pub(super) value: ReasonValueView<'a>,
}

#[derive(Debug, PartialEq)]
pub(super) enum ReasonValueView<'a> {
    ConditionArg(u32),
    Literal(ScalarView<'a>),
}

#[derive(Debug)]
pub(super) struct Bindings<'a, 'envelope> {
    envelope: &'envelope Envelope<'a>,
    rows: &'a [[u8; BINDING_WIDTH as usize]],
}

impl<'a> Bindings<'a, '_> {
    pub(super) fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = Result<BindingView<'a>, AvailabilityReasonError>> + '_ {
        self.rows.iter().map(|row| read_binding(self.envelope, row))
    }
}

#[derive(Debug)]
struct Rows<'a, 'envelope> {
    envelope: &'envelope Envelope<'a>,
    reasons: Table<'a>,
    mappings: Table<'a>,
    bindings: &'a [[u8; BINDING_WIDTH as usize]],
}

struct MappingRow<'a> {
    function: &'a str,
    reason: &'a str,
    args: Range<u32>,
}

impl<'a, 'envelope> AvailabilityReasons<'a, 'envelope> {
    pub(super) fn read(envelope: &'envelope Envelope<'a>) -> Result<Self, AvailabilityReasonError> {
        let reasons = envelope
            .table(REASON_TABLE)
            .ok_or(AvailabilityReasonError::Table)?;
        let mappings = envelope
            .table(MAPPING_TABLE)
            .ok_or(AvailabilityReasonError::Table)?;
        let bindings = envelope
            .table(BINDING_TABLE)
            .ok_or(AvailabilityReasonError::Table)?;
        if [reasons.row_width, mappings.row_width, bindings.row_width]
            != [REASON_WIDTH, MAPPING_WIDTH, BINDING_WIDTH]
        {
            return Err(AvailabilityReasonError::Table);
        }
        let rows = Rows {
            envelope,
            reasons,
            mappings,
            bindings: bindings.rows.as_chunks().0,
        };
        let mut remaining = envelope.body_strings.len();
        rows.validate_references(bindings.row_count, &mut remaining)?;
        let reason_lookup = LookupRows::read(
            envelope,
            REASON_LOOKUP_TABLE,
            rows.reasons.row_count,
            &mut remaining,
        )
        .map_err(AvailabilityReasonError::Lookup)?;
        let mapping_lookup = LookupRows::read(
            envelope,
            MAPPING_LOOKUP_TABLE,
            rows.mappings.row_count,
            &mut remaining,
        )
        .map_err(AvailabilityReasonError::Lookup)?;

        // Every string reference is budgeted before trimming, scanning or comparing text.
        for ordinal in 0..rows.reasons.row_count {
            let reason = rows.reason(ordinal)?;
            if reason.id.trim().is_empty() {
                return Err(AvailabilityReasonError::Id);
            }
            validate_template(reason.template)?;
        }
        let reason_lookup = reason_lookup
            .validate(|ordinal| rows.key(&rows.reasons, ordinal))
            .map_err(AvailabilityReasonError::Lookup)?;
        let mapping_lookup = mapping_lookup
            .validate(|ordinal| rows.key(&rows.mappings, ordinal))
            .map_err(AvailabilityReasonError::Lookup)?;
        Ok(Self {
            rows,
            reason_lookup,
            mapping_lookup,
        })
    }

    pub(super) fn get_reason(&self, ordinal: u32) -> Option<ReasonView<'a>> {
        self.rows.reason(ordinal).ok()
    }

    pub(super) fn find_reason(&self, id: &str) -> Option<ReasonView<'a>> {
        self.get_reason(self.reason_lookup.find(id)?)
    }

    pub(super) fn get_mapping(&self, ordinal: u32) -> Option<MappingView<'a, 'envelope>> {
        self.rows.mapping(ordinal).ok()
    }

    pub(super) fn find_mapping(&self, function: &str) -> Option<MappingView<'a, 'envelope>> {
        self.get_mapping(self.mapping_lookup.find(function)?)
    }
}

impl<'a, 'envelope> Rows<'a, 'envelope> {
    fn validate_references(
        &self,
        binding_count: u32,
        remaining: &mut usize,
    ) -> Result<(), AvailabilityReasonError> {
        let charge = |value, remaining: &mut usize| {
            charge_string(value, remaining).ok_or(AvailabilityReasonError::StringBudget)
        };
        for ordinal in 0..self.reasons.row_count {
            let reason = self.reason(ordinal)?;
            charge(reason.id, remaining)?;
            charge(reason.template, remaining)?;
        }
        let mut next = 0;
        for ordinal in 0..self.mappings.row_count {
            let mapping = self.mapping_row(ordinal)?;
            if mapping.args.start != next || mapping.args.end > binding_count {
                return Err(AvailabilityReasonError::ArgumentRange);
            }
            next = mapping.args.end;
            charge(mapping.function, remaining)?;
        }
        if next != binding_count {
            return Err(AvailabilityReasonError::ArgumentRange);
        }
        for row in self.bindings {
            let binding = read_binding(self.envelope, row)?;
            charge(binding.name, remaining)?;
            if let ReasonValueView::Literal(ScalarView::String(value)) = binding.value {
                charge(value, remaining)?;
            }
        }
        Ok(())
    }

    fn key(&self, table: &Table<'_>, ordinal: u32) -> Option<&'a str> {
        read_string(self.envelope, table.row(ordinal)?, 0)
    }

    fn reason(&self, ordinal: u32) -> Result<ReasonView<'a>, AvailabilityReasonError> {
        let row = self
            .reasons
            .row(ordinal)
            .ok_or(AvailabilityReasonError::Table)?;
        Ok(ReasonView {
            id: read_string(self.envelope, row, 0).ok_or(AvailabilityReasonError::Id)?,
            template: read_string(self.envelope, row, STRING_REF_LEN)
                .ok_or(AvailabilityReasonError::Template)?,
        })
    }

    fn mapping_row(&self, ordinal: u32) -> Result<MappingRow<'a>, AvailabilityReasonError> {
        let row = self
            .mappings
            .row(ordinal)
            .ok_or(AvailabilityReasonError::Table)?;
        let function = read_string(self.envelope, row, 0)
            .filter(|function| !function.is_empty())
            .ok_or(AvailabilityReasonError::Function)?;
        let target = word(row, 8).ok_or(AvailabilityReasonError::Table)?;
        let reason = self
            .key(&self.reasons, target)
            .ok_or(AvailabilityReasonError::ReasonReference)?;
        let start = word(row, 12).ok_or(AvailabilityReasonError::Table)?;
        let count = word(row, 16).ok_or(AvailabilityReasonError::Table)?;
        let end = start
            .checked_add(count)
            .ok_or(AvailabilityReasonError::ArgumentRange)?;
        Ok(MappingRow {
            function,
            reason,
            args: start..end,
        })
    }

    fn mapping(&self, ordinal: u32) -> Result<MappingView<'a, 'envelope>, AvailabilityReasonError> {
        let row = self.mapping_row(ordinal)?;
        let rows = self
            .bindings
            .get(index(row.args.start)?..index(row.args.end)?)
            .ok_or(AvailabilityReasonError::ArgumentRange)?;
        Ok(MappingView {
            function: row.function,
            reason: row.reason,
            args: Bindings {
                envelope: self.envelope,
                rows,
            },
        })
    }
}

fn read_string<'a>(envelope: &Envelope<'a>, row: &[u8], offset: usize) -> Option<&'a str> {
    envelope.body_string(word(row, offset)?, word(row, offset + 4)?)
}

fn read_binding<'a>(
    envelope: &Envelope<'a>,
    row: &[u8; BINDING_WIDTH as usize],
) -> Result<BindingView<'a>, AvailabilityReasonError> {
    let name = read_string(envelope, row, 0)
        .filter(|name| !name.is_empty())
        .ok_or(AvailabilityReasonError::ArgumentName)?;
    let value = row
        .last_chunk::<SCALAR_LEN>()
        .ok_or(AvailabilityReasonError::Table)?;
    let value = if word(value, 0) == Some(CONDITION_ARG) {
        if word(value, 8) != Some(0) {
            return Err(AvailabilityReasonError::ConditionArg);
        }
        ReasonValueView::ConditionArg(word(value, 4).ok_or(AvailabilityReasonError::ConditionArg)?)
    } else {
        ReasonValueView::Literal(
            scalar::read(envelope, value).map_err(AvailabilityReasonError::Scalar)?,
        )
    };
    Ok(BindingView { name, value })
}

fn validate_template(template: &str) -> Result<(), AvailabilityReasonError> {
    visit_placeholders(template, has_placeholder_shape, |_, _| {})
        .map_err(|_| AvailabilityReasonError::Template)
}
