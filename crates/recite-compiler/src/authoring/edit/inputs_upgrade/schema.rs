//! Which inputs a schema must declare for the upgrade, and which lines it can't serve yet.

use std::collections::BTreeMap;

use recite_core::DocumentKey;
use recite_core::ast::{InterpolationType, PLURAL_COUNT_BINDING};
use recite_core::schema::ProjectSchema;

use super::{Bound, UpgradeSchemaAccess};

/// An input the schema doesn't declare yet.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct InputDeclaration {
    pub name: String,
    pub value_type: InterpolationType,
    /// How many bindings named each type when they disagreed. A plural count needs an int; a shown
    /// value prints whatever the game gives, so otherwise the most used type is declared.
    pub disagreement: Vec<(InterpolationType, usize)>,
}

/// A line or choice the upgrade leaves on `bind=`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct HeldStatement {
    pub document: DocumentKey,
    pub line: u32,
    pub reason: HoldReason,
}

/// Exhaustive, so each host decides how to explain a new reason.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HoldReason {
    /// The read-only schema doesn't declare these inputs.
    Undeclared(Vec<(String, InterpolationType)>),
    /// The schema declares the plural count's input as something other than an int.
    PluralInputNotInt {
        input: String,
        declared: InterpolationType,
    },
    /// A plural line shows the game's `count` under another name while its form follows another
    /// input. Read from inputs, `{count}` on a plural line can only mean the line's count.
    CountShownBesideOtherCount { placeholder: String },
}

/// Every input the statements read, with the type to declare for it.
pub(super) fn undeclared(statements: &[Bound<'_>]) -> Vec<InputDeclaration> {
    let mut uses = BTreeMap::<&str, (bool, Vec<(InterpolationType, usize)>)>::new();
    for statement in statements {
        let plural_input = statement.plural_input();
        for binding in statement.bindings {
            let (plural, counts) = uses.entry(binding.value.as_str()).or_default();
            *plural |= plural_input == Some(binding.value.as_str());
            match counts
                .iter_mut()
                .find(|(value_type, _)| *value_type == binding.value_type)
            {
                Some((_, count)) => *count += 1,
                None => counts.push((binding.value_type, 1)),
            }
        }
    }
    uses.into_iter()
        .map(|(name, (plural, counts))| {
            // `max_by_key` keeps the last maximum; reversing keeps the first-seen type on a tie.
            let most_used = counts
                .iter()
                .rev()
                .max_by_key(|(_, count)| *count)
                .map_or(InterpolationType::String, |(value_type, _)| *value_type);
            InputDeclaration {
                name: name.to_owned(),
                value_type: if plural {
                    InterpolationType::Integer
                } else {
                    most_used
                },
                disagreement: if counts.len() > 1 { counts } else { Vec::new() },
            }
        })
        .collect()
}

/// The declarations at least one moving statement reads.
pub(super) fn used(
    declarations: Vec<InputDeclaration>,
    moving: &[Bound<'_>],
) -> Vec<InputDeclaration> {
    declarations
        .into_iter()
        .filter(|declaration| {
            moving.iter().any(|statement| {
                statement
                    .bindings
                    .iter()
                    .any(|binding| binding.value == declaration.name)
            })
        })
        .collect()
}

pub(super) fn hold_reason(
    statement: &Bound<'_>,
    schema: Option<&ProjectSchema>,
    declarations: &[InputDeclaration],
    access: UpgradeSchemaAccess,
) -> Option<HoldReason> {
    if let Some(input) = statement.plural_input()
        && input != PLURAL_COUNT_BINDING
        && let Some(shown) = statement.bindings.iter().find(|binding| {
            binding.name != PLURAL_COUNT_BINDING && binding.value == PLURAL_COUNT_BINDING
        })
    {
        return Some(HoldReason::CountShownBesideOtherCount {
            placeholder: shown.name.clone(),
        });
    }
    let schema = schema?;
    if let Some(input) = statement.plural_input()
        && let Some(declared) = schema.inputs.get(input)
        && declared.value_type != InterpolationType::Integer
    {
        return Some(HoldReason::PluralInputNotInt {
            input: input.to_owned(),
            declared: declared.value_type,
        });
    }
    if access == UpgradeSchemaAccess::Editable {
        return None;
    }
    let mut missing = statement
        .bindings
        .iter()
        .filter_map(|binding| {
            declarations
                .iter()
                .find(|declaration| declaration.name == binding.value)
                .map(|declaration| (declaration.name.clone(), declaration.value_type))
        })
        .collect::<Vec<_>>();
    missing.sort_by(|left, right| left.0.cmp(&right.0));
    missing.dedup();
    (!missing.is_empty()).then_some(HoldReason::Undeclared(missing))
}
