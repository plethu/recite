use crate::ast::{InterpolationType, PLURAL_COUNT_BINDING};
use crate::compiled::CompiledInterpolationMode;
use crate::lexical::has_placeholder_shape;
use crate::text::visit_placeholders;

use super::super::strings::StringBudget;
use super::{
    BindingView, Bindings, InterpolationError, InterpolationRows, InterpolationView, ORDINAL_LEN,
    Result, RowCounts, TextPair, Witness, add_size, index, wire_size,
};

impl InterpolationRows<'_> {
    pub(super) fn validate(&self, counts: RowCounts, remaining: &mut StringBudget) -> Result<()> {
        if self.descriptors.len() != index(add_size(counts.lines, counts.choices)?)?
            || self.ordinals.len() != self.bindings.len()
        {
            return Err(InterpolationError::Table);
        }

        // Charge every stored reference before any text comparisons or scans. Legacy authored
        // text shares the decoded field by construction and is never scanned separately.
        let mut budget = *remaining;
        let mut charge = |value: &str| budget.charge(value).ok_or(InterpolationError::StringBudget);
        let mut next = 0;
        for ordinal in 0..self.descriptors.len() {
            let (view, range) = self.descriptor::<true>(ordinal)?;
            if range.start != next {
                return Err(InterpolationError::Partition);
            }
            next = range.end;
            charge(view.singular.decoded)?;
            if view.mode == CompiledInterpolationMode::Current {
                charge(view.singular.authored)?;
            } else if !range.is_empty() {
                return Err(InterpolationError::Binding);
            }
            if let Some(pair) = view.plural {
                if ordinal >= index(counts.lines)? {
                    return Err(InterpolationError::Plural);
                }
                charge(pair.decoded)?;
                charge(pair.authored)?;
            }
            for binding in view.bindings.iter() {
                let binding = binding?;
                charge(binding.name)?;
                charge(binding.value)?;
            }
        }
        if next != self.bindings.len() {
            return Err(InterpolationError::Partition);
        }

        for ordinal in 0..self.descriptors.len() {
            let (view, range) = self.descriptor::<true>(ordinal)?;
            if view.mode == CompiledInterpolationMode::Current {
                validate_current(&view, &self.ordinals[range])?;
            }
        }
        *remaining = budget;
        Ok(())
    }
}

fn validate_current(view: &InterpolationView<'_>, ordinals: &[[u8; ORDINAL_LEN]]) -> Result<()> {
    let mut previous = None;
    let mut required = 0usize;
    let mut has_count = false;
    for bytes in ordinals {
        let (binding, witness) = binding_at(&view.bindings, *bytes)?;
        if previous.is_some_and(|name| name >= binding.name) {
            return Err(InterpolationError::Order);
        }
        previous = Some(binding.name);
        if !has_placeholder_shape(binding.name) || !has_placeholder_shape(binding.value) {
            return Err(InterpolationError::Binding);
        }
        let is_count = binding.name == PLURAL_COUNT_BINDING
            && binding.value_type == InterpolationType::Integer;
        has_count |= is_count;
        match witness {
            Witness::Unused if !(is_count && view.plural.is_some()) => {
                return Err(InterpolationError::Witness);
            }
            Witness::Unused => {}
            Witness::Plural(_) if view.plural.is_none() => return Err(InterpolationError::Witness),
            _ => required = required.checked_add(1).ok_or(InterpolationError::Witness)?,
        }
    }
    if view.plural.is_some() && !has_count {
        return Err(InterpolationError::Plural);
    }

    for pair in [Some(view.singular), view.plural].into_iter().flatten() {
        if !decoded_matches(pair) {
            return Err(InterpolationError::Text);
        }
    }

    // A name can match its witness at only one position across both arms. Requiring
    // exactly one match per used binding establishes coverage without a per-row bitmap.
    let mut matched = 0usize;
    visit_occurrences(
        view.singular.authored,
        view.plural.map(|pair| pair.authored),
        |name, occurrence| {
            let witness = find_witness(&view.bindings, ordinals, name)?;
            // Unused sorts after both arms, so any occurrence disqualifies it.
            if occurrence < witness {
                return Err(InterpolationError::Witness);
            }
            if occurrence == witness {
                matched = matched.checked_add(1).ok_or(InterpolationError::Witness)?;
            }
            Ok(())
        },
    )?;
    if matched != required {
        return Err(InterpolationError::Witness);
    }
    Ok(())
}

fn binding_at<'a>(
    bindings: &Bindings<'a>,
    ordinal: [u8; ORDINAL_LEN],
) -> Result<(BindingView<'a>, Witness)> {
    let row = bindings
        .rows
        .get(index(u32::from_le_bytes(ordinal))?)
        .ok_or(InterpolationError::Order)?;
    Ok((bindings.decode(row)?, Witness::read(row)?))
}

fn find_witness(
    bindings: &Bindings<'_>,
    ordinals: &[[u8; ORDINAL_LEN]],
    name: &str,
) -> Result<Witness> {
    use std::cmp::Ordering;

    let mut search = ordinals;
    loop {
        let (lower, rest) = search.split_at(search.len() / 2);
        let Some((middle, upper)) = rest.split_first() else {
            return Err(InterpolationError::Binding);
        };
        let (binding, witness) = binding_at(bindings, *middle)?;
        search = match binding.name.cmp(name) {
            Ordering::Less => upper,
            Ordering::Greater => lower,
            Ordering::Equal => return Ok(witness),
        };
    }
}

pub(super) fn visit_occurrences(
    singular: &str,
    plural: Option<&str>,
    mut visit: impl FnMut(&str, Witness) -> Result<()>,
) -> Result<()> {
    for (source, witness) in [
        (Some(singular), Witness::Singular as fn(u32) -> Witness),
        (plural, Witness::Plural),
    ] {
        if let Some(source) = source {
            let mut result = Ok(());
            visit_placeholders(source, has_placeholder_shape, |range, name| {
                if result.is_ok() {
                    result = wire_size(range.start)
                        .map_err(Into::into)
                        .and_then(|offset| visit(name, witness(offset)));
                }
            })
            .map_err(|_| InterpolationError::Text)?;
            result?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Escapes {
    Braces,
    BracesAndBrackets,
    PairedBackslashes,
}

pub(super) fn decoded_matches(pair: TextPair<'_>) -> bool {
    if pair.decoded.len() > pair.authored.len() {
        return false;
    }
    if memchr::memchr(b'\\', pair.authored.as_bytes()).is_none() {
        return pair.decoded == pair.authored;
    }
    [
        Escapes::Braces,
        Escapes::BracesAndBrackets,
        Escapes::PairedBackslashes,
    ]
    .into_iter()
    .any(|escapes| decoded_bytes(pair.authored, escapes).eq(pair.decoded.bytes()))
}

fn decoded_bytes(authored: &str, escapes: Escapes) -> impl Iterator<Item = u8> + '_ {
    let mut source = authored.bytes().peekable();
    let mut pending = None;
    std::iter::from_fn(move || {
        if pending.is_some() {
            return pending.take();
        }
        let byte = source.next()?;
        if byte != b'\\' {
            return Some(byte);
        }
        match source.peek() {
            Some(b'{' | b'}') => source.next(),
            Some(b'[' | b']') if matches!(escapes, Escapes::BracesAndBrackets) => source.next(),
            _ => {
                if matches!(escapes, Escapes::PairedBackslashes) {
                    pending = source.next();
                }
                Some(byte)
            }
        }
    })
}
