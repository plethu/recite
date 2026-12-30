use crate::ast::InterpolationType;
use crate::compiled::{
    CompiledChoice, CompiledInterpolationBinding, CompiledInterpolationMode, CompiledLine,
};

use super::super::strings::{STRING_REF_LEN, append_body_string};
use super::super::{EnvelopeError, row_bytes};
use super::validate::visit_occurrences;
use super::{
    BINDING_LEN, HAS_PLURAL, INTERPOLATION_WIDTHS, InterpolationError, InterpolationRows, LEGACY,
    Pool, Result, RowCounts, TextPair, Witness, add_size, index, wire_size,
};

pub(in super::super) fn table_byte_lengths(
    lines: &[CompiledLine],
    choices: &[CompiledChoice],
) -> Result<[usize; 3]> {
    let rows = add_size(wire_size(lines.len())?, wire_size(choices.len())?)?;
    let bindings = lines
        .iter()
        .map(|line| line.interpolation_bindings.len())
        .chain(
            choices
                .iter()
                .map(|choice| choice.interpolation_bindings.len()),
        )
        .try_fold(0, |count, len| add_size(count, wire_size(len)?))?;
    let [desc_width, binding_width, ordinal_width] = INTERPOLATION_WIDTHS;
    Ok([
        index(row_bytes(rows, desc_width)?)?,
        index(row_bytes(bindings, binding_width)?)?,
        index(row_bytes(bindings, ordinal_width)?)?,
    ])
}

pub(in super::super) fn encode(
    lines: &[CompiledLine],
    choices: &[CompiledChoice],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 3]> {
    let lengths = table_byte_lengths(lines, choices)?;
    let mut tables = [Vec::new(), Vec::new(), Vec::new()];
    for (table, len) in tables.iter_mut().zip(lengths) {
        table
            .try_reserve_exact(len)
            .map_err(|_| EnvelopeError::Allocation)?;
    }
    let original_len = pool.len();
    let result = (|| {
        let mut writer = Writer {
            tables,
            pool,
            pool_offset,
            next_binding: 0,
        };
        for line in lines {
            let plural = match (
                line.plural_source_text.as_deref(),
                line.authored_plural_source_text.as_deref(),
            ) {
                (None, None) => None,
                (Some(decoded), Some(authored)) => Some(TextPair { decoded, authored }),
                _ => return Err(InterpolationError::Plural),
            };
            writer.row(&Input {
                mode: line.interpolation_mode,
                singular: TextPair {
                    decoded: &line.source_text,
                    authored: &line.authored_source_text,
                },
                plural,
                bindings: &line.interpolation_bindings,
            })?;
        }
        for choice in choices {
            writer.row(&Input {
                mode: choice.interpolation_mode,
                singular: TextPair {
                    decoded: &choice.source_text,
                    authored: &choice.authored_source_text,
                },
                plural: None,
                bindings: &choice.interpolation_bindings,
            })?;
        }
        let counts = RowCounts {
            lines: wire_size(lines.len())?,
            choices: wire_size(choices.len())?,
        };
        let strings = Pool {
            offset: pool_offset,
            text: writer.pool,
        };
        let rows =
            InterpolationRows::from_tables(strings, writer.tables.each_ref().map(Vec::as_slice))?;
        rows.validate(counts, &mut (strings.text.len() - original_len))?;
        Ok(writer.tables)
    })();
    if result.is_err() {
        pool.truncate(original_len);
    }
    result
}

struct Input<'a> {
    mode: CompiledInterpolationMode,
    singular: TextPair<'a>,
    plural: Option<TextPair<'a>>,
    bindings: &'a [CompiledInterpolationBinding],
}

struct Writer<'a> {
    tables: [Vec<u8>; 3],
    pool: &'a mut String,
    pool_offset: u32,
    next_binding: u32,
}

impl Writer<'_> {
    fn row(&mut self, input: &Input<'_>) -> Result<()> {
        let [descriptors, bindings, ordinals] = &mut self.tables;
        let legacy = input.mode == CompiledInterpolationMode::Legacy;
        let flags = match (legacy, input.plural) {
            (true, Some(_)) => return Err(InterpolationError::Plural),
            (true, None) if !input.bindings.is_empty() => return Err(InterpolationError::Binding),
            (true, None) => LEGACY,
            (false, Some(_)) => HAS_PLURAL,
            (false, None) => 0,
        };
        descriptors.extend_from_slice(&flags.to_le_bytes());
        descriptors.extend_from_slice(&append_body_string(
            self.pool,
            self.pool_offset,
            input.singular.decoded,
        )?);
        if legacy {
            if input.singular.authored != input.singular.decoded {
                return Err(InterpolationError::Text);
            }
            descriptors.extend_from_slice(&[0; STRING_REF_LEN]);
        } else {
            descriptors.extend_from_slice(&append_body_string(
                self.pool,
                self.pool_offset,
                input.singular.authored,
            )?);
        }
        if let Some(pair) = input.plural {
            for text in [pair.decoded, pair.authored] {
                descriptors.extend_from_slice(&append_body_string(
                    self.pool,
                    self.pool_offset,
                    text,
                )?);
            }
        } else {
            descriptors.extend_from_slice(&[0; 2 * STRING_REF_LEN]);
        }
        let count = wire_size(input.bindings.len())?;
        descriptors.extend_from_slice(&self.next_binding.to_le_bytes());
        descriptors.extend_from_slice(&count.to_le_bytes());
        self.next_binding = add_size(self.next_binding, count)?;
        if legacy {
            return Ok(());
        }

        // Each append contributes fresh pool bytes before witness construction scans the row.
        let start = bindings.len();
        for binding in input.bindings {
            for text in [&binding.name, &binding.value] {
                bindings.extend_from_slice(&append_body_string(self.pool, self.pool_offset, text)?);
            }
            let kind: u32 = match binding.value_type {
                InterpolationType::String => 0,
                InterpolationType::Integer => 1,
                InterpolationType::Float => 2,
                InterpolationType::Boolean => 3,
            };
            bindings.extend_from_slice(&kind.to_le_bytes());
            bindings.extend_from_slice(&[0; 8]);
        }
        write_witnesses(input, &mut bindings[start..], ordinals)
    }
}

fn write_witnesses(input: &Input<'_>, bindings: &mut [u8], ordinals: &mut Vec<u8>) -> Result<()> {
    let mut sorted = Vec::new();
    sorted
        .try_reserve_exact(input.bindings.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    sorted.extend(
        input
            .bindings
            .iter()
            .zip(0u32..)
            .map(|(binding, ordinal)| (binding.name.as_str(), ordinal, Witness::Unused)),
    );
    sorted.sort_unstable_by_key(|&(name, _, _)| name);
    if sorted.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(InterpolationError::Order);
    }
    visit_occurrences(
        input.singular.authored,
        input.plural.map(|pair| pair.authored),
        |name, witness| {
            let position = sorted
                .binary_search_by_key(&name, |&(key, _, _)| key)
                .map_err(|_| InterpolationError::Binding)?;
            let stored = &mut sorted[position].2;
            *stored = (*stored).min(witness);
            Ok(())
        },
    )?;
    let rows = bindings.as_chunks_mut::<BINDING_LEN>().0;
    for (_, ordinal, witness) in sorted {
        ordinals.extend_from_slice(&ordinal.to_le_bytes());
        let (tag, offset): (u32, u32) = match witness {
            Witness::Unused => (0, 0),
            Witness::Singular(offset) => (1, offset),
            Witness::Plural(offset) => (2, offset),
        };
        let row = rows
            .get_mut(index(ordinal)?)
            .ok_or(InterpolationError::Partition)?;
        row[20..24].copy_from_slice(&tag.to_le_bytes());
        row[24..28].copy_from_slice(&offset.to_le_bytes());
    }
    Ok(())
}
