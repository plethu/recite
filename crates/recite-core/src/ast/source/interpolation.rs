use std::collections::BTreeSet;

use crate::SourceExtent;
use crate::extract_placeholder_names;
use crate::schema::ProjectSchema;

/// The binding name a plural line's count is compiled under, whichever input supplies it.
pub const PLURAL_COUNT_BINDING: &str = "count";

/// A named source-level interpolation binding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterpolationBinding {
    pub name: String,
    pub value: String,
    pub value_type: InterpolationType,
}

impl InterpolationBinding {
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        value: impl Into<String>,
        value_type: InterpolationType,
    ) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            value_type,
        }
    }
}

/// Scalar types accepted by interpolation bindings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterpolationType {
    String,
    Integer,
    Float,
    Boolean,
}

impl InterpolationType {
    /// How source text and schemas spell the type.
    #[must_use]
    pub const fn spelling(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "int",
            Self::Float => "float",
            Self::Boolean => "bool",
        }
    }

    #[must_use]
    pub fn from_spelling(spelling: &str) -> Option<Self> {
        [Self::String, Self::Integer, Self::Float, Self::Boolean]
            .into_iter()
            .find(|value_type| value_type.spelling() == spelling)
    }
}

/// Where a line's or choice's placeholders get their values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Interpolation {
    /// Each placeholder names a schema input. A plural line names the input that picks its form.
    Inputs { plural: Option<PluralInput> },
    /// `bind=` declares every placeholder on the line, with its type and the game's value.
    Bound(Vec<InterpolationBinding>),
}

impl Default for Interpolation {
    fn default() -> Self {
        Self::Inputs { plural: None }
    }
}

impl Interpolation {
    /// The bindings the texts' placeholders read. Inputs take their types from the schema; without
    /// one, a placeholder reads a string and a plural count an integer. A placeholder or plural
    /// input the schema doesn't declare has no binding: validation reports it.
    #[must_use]
    pub fn bindings(
        &self,
        texts: &[&str],
        schema: Option<&ProjectSchema>,
    ) -> Vec<InterpolationBinding> {
        let plural = match self {
            Self::Bound(bindings) => return bindings.clone(),
            Self::Inputs { plural } => plural.as_ref(),
        };
        let input_type = |name: &str, unschematised: InterpolationType| match schema {
            Some(schema) => schema.inputs.get(name).map(|input| input.value_type),
            None => Some(unschematised),
        };
        let placeholders = texts
            .iter()
            .filter_map(|text| extract_placeholder_names(text).ok())
            .flatten()
            .collect::<BTreeSet<_>>();
        let mut bindings = placeholders
            .into_iter()
            .filter_map(|name| {
                let unschematised = if plural.is_some_and(|plural| plural.name == name) {
                    InterpolationType::Integer
                } else {
                    InterpolationType::String
                };
                let value_type = input_type(&name, unschematised)?;
                Some(InterpolationBinding::new(name.clone(), name, value_type))
            })
            .collect::<Vec<_>>();
        let has_count = bindings
            .iter()
            .any(|binding| binding.name == PLURAL_COUNT_BINDING);
        if let Some(plural) = plural
            && !(has_count && plural.name == PLURAL_COUNT_BINDING)
            && let Some(value_type) = input_type(&plural.name, InterpolationType::Integer)
        {
            bindings.push(InterpolationBinding::new(
                PLURAL_COUNT_BINDING,
                plural.name.clone(),
                value_type,
            ));
        }
        bindings
    }
}

/// The input a plural line's `plural=` names, and where its value sits on the header.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PluralInput {
    pub name: String,
    pub extent: SourceExtent,
}

impl PluralInput {
    #[must_use]
    pub fn new(name: impl Into<String>, extent: SourceExtent) -> Self {
        Self {
            name: name.into(),
            extent,
        }
    }
}
