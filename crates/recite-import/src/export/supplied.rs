//! What the game supplies for an export: something to call for each effect and condition, and a
//! value for each placeholder.
use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::InterpolationType;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CallKind {
    Condition,
    Effect,
}

/// An effect or condition the exported dialogue uses.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[non_exhaustive]
pub struct ExportedCall {
    pub kind: CallKind,
    /// Its name in Recite.
    pub name: String,
    pub exported_name: String,
}

/// A placeholder the exported dialogue shows, which is a variable in the tool.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ExportedValue {
    /// Its name in Recite.
    pub name: String,
    pub exported_name: String,
    pub value_type: InterpolationType,
}

impl ExportedValue {
    /// What the variable is until the game sets it, as every tool writes it.
    pub(super) const fn empty(&self) -> &'static str {
        match self.value_type {
            InterpolationType::String => "\"\"",
            InterpolationType::Integer => "0",
            InterpolationType::Float => "0.0",
            InterpolationType::Boolean => "false",
        }
    }
}

#[derive(Default)]
pub(super) struct Supplied {
    calls: BTreeSet<ExportedCall>,
    values: BTreeMap<String, ExportedValue>,
}

impl Supplied {
    pub(super) fn call(&mut self, kind: CallKind, name: &str, exported_name: &str) {
        self.calls.insert(ExportedCall {
            kind,
            name: name.to_owned(),
            exported_name: exported_name.to_owned(),
        });
    }

    /// Whether this is the first use to show the value's type. Another type wins over the string
    /// that a placeholder without a schema is read as.
    pub(super) fn value(
        &mut self,
        name: &str,
        exported_name: &str,
        value_type: InterpolationType,
    ) -> bool {
        match self.values.get_mut(exported_name) {
            Some(known)
                if known.value_type == InterpolationType::String
                    && known.value_type != value_type =>
            {
                known.value_type = value_type;
                true
            }
            Some(_) => false,
            None => {
                let value = ExportedValue {
                    name: name.to_owned(),
                    exported_name: exported_name.to_owned(),
                    value_type,
                };
                self.values.insert(exported_name.to_owned(), value);
                true
            }
        }
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &ExportedValue> {
        self.values.values()
    }

    pub(super) fn into_parts(self) -> (Vec<ExportedCall>, Vec<ExportedValue>) {
        (
            self.calls.into_iter().collect(),
            self.values.into_values().collect(),
        )
    }
}
