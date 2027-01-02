use crate::compiled::{
    CompiledAvailabilityReason, CompiledAvailabilityReasonArgValue,
    CompiledConditionAvailabilityReason,
};

use super::super::row_writer::RowWriter;

use super::super::lookup;
use super::super::scalar;
use super::super::strings::append_body_string;
use super::super::{EnvelopeError, add_size, index, row_bytes, wire_size};
use super::{
    AVAILABILITY_REASON_WIDTHS, AvailabilityReasonError, CONDITION_ARG, validate_template,
};

pub(in super::super) fn table_byte_lengths(
    reasons: &[CompiledAvailabilityReason],
    mappings: &[CompiledConditionAvailabilityReason],
) -> Result<[usize; 5], EnvelopeError> {
    let reason_count = wire_size(reasons.len())?;
    let mapping_count = wire_size(mappings.len())?;
    let binding_count = mappings.iter().try_fold(0, |total, mapping| {
        add_size(total, wire_size(mapping.args.len())?)
    })?;
    let counts = [
        reason_count,
        mapping_count,
        binding_count,
        reason_count,
        mapping_count,
    ];
    let mut lengths = [0; 5];
    for ((length, count), width) in lengths
        .iter_mut()
        .zip(counts)
        .zip(AVAILABILITY_REASON_WIDTHS)
    {
        *length = index(row_bytes(count, width)?)?;
    }
    Ok(lengths)
}

#[cfg(test)]
pub(in super::super) fn encode(
    reasons: &[CompiledAvailabilityReason],
    mappings: &[CompiledConditionAvailabilityReason],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 5], AvailabilityReasonError> {
    super::super::row_writer::test_rows(table_byte_lengths(reasons, mappings)?, |rows| {
        encode_into(reasons, mappings, pool, pool_offset, rows)
    })
}

pub(in super::super) fn encode_into(
    reasons: &[CompiledAvailabilityReason],
    mappings: &[CompiledConditionAvailabilityReason],
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 5],
) -> Result<(), AvailabilityReasonError> {
    let reason_order = sorted_entries(
        reasons.iter().map(|reason| reason.id.as_str()),
        AvailabilityReasonError::Id,
    )?;
    let mapping_order = sorted_entries(
        mappings.iter().map(|mapping| mapping.function.as_str()),
        AvailabilityReasonError::Function,
    )?;

    let [
        reason_rows,
        mapping_rows,
        binding_rows,
        reason_lookup,
        mapping_lookup,
    ] = tables;

    let initial_len = pool.len();
    let result = (|| {
        for reason in reasons {
            validate_template(&reason.template)?;
            reason_rows.extend_from_slice(&append_body_string(
                pool,
                pool_offset,
                reason.id.as_str(),
            )?)?;
            reason_rows.extend_from_slice(&append_body_string(
                pool,
                pool_offset,
                &reason.template,
            )?)?;
        }

        let mut start = 0;
        for mapping in mappings {
            if mapping.function.is_empty() {
                return Err(AvailabilityReasonError::Function);
            }
            let entry = reason_order
                .binary_search_by_key(&mapping.reason.as_str(), |&(id, _)| id)
                .map_err(|_| AvailabilityReasonError::ReasonReference)?;
            let target = reason_order[entry].1;
            let count = wire_size(mapping.args.len())?;
            mapping_rows.extend_from_slice(&append_body_string(
                pool,
                pool_offset,
                &mapping.function,
            )?)?;
            for word in [target, start, count] {
                mapping_rows.extend_from_slice(&word.to_le_bytes())?;
            }
            start = add_size(start, count)?;
            for arg in &mapping.args {
                if arg.name.is_empty() {
                    return Err(AvailabilityReasonError::ArgumentName);
                }
                binding_rows.extend_from_slice(&append_body_string(
                    pool,
                    pool_offset,
                    &arg.name,
                )?)?;
                match &arg.value {
                    CompiledAvailabilityReasonArgValue::ConditionArg(ordinal) => {
                        for word in [CONDITION_ARG, *ordinal, 0] {
                            binding_rows.extend_from_slice(&word.to_le_bytes())?;
                        }
                    }
                    CompiledAvailabilityReasonArgValue::Literal(value) => {
                        binding_rows.extend_from_slice(
                            &scalar::encode(value, pool, pool_offset)
                                .map_err(AvailabilityReasonError::Scalar)?,
                        )?;
                    }
                }
            }
        }
        lookup::encode_into(reason_order.into_iter(), pool, pool_offset, reason_lookup)?;
        lookup::encode_into(mapping_order.into_iter(), pool, pool_offset, mapping_lookup)?;
        Ok(())
    })();
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result
}

fn sorted_entries<'a>(
    keys: impl ExactSizeIterator<Item = &'a str>,
    duplicate: AvailabilityReasonError,
) -> Result<Vec<(&'a str, u32)>, AvailabilityReasonError> {
    let mut entries = Vec::new();
    entries
        .try_reserve_exact(keys.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    entries.extend(keys.zip(0u32..));
    entries.sort_unstable_by_key(|&(key, _)| key);
    if entries.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(duplicate);
    }
    Ok(entries)
}
