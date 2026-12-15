//! Both of the manifest's formats decode through one deserializer over JSON text, so its code is
//! built once rather than once for each format's parser. A TOML source becomes JSON text first:
//! the manifest's shapes are JSON's, and TOML's parser has already refused duplicate keys, which
//! JSON's named entries must still see.

use std::fmt::Write as _;

use toml_edit::{Item, Table, Value};

use super::raw::RawManifest;

/// Decode a JSON manifest's text.
pub(crate) fn decode_json(text: &str) -> Result<RawManifest, serde_json::Error> {
    serde_json::from_str(text)
}

/// Why a TOML source's values don't fit the manifest's shape, and where.
#[derive(Debug)]
pub(crate) struct TomlDecodeError {
    /// Table keys, with `[index]` for array elements, as [`super::TomlSpanIndex`] spells paths.
    pub(crate) path: Vec<String>,
    pub(crate) message: String,
}

/// Decode a TOML source's tables.
pub(crate) fn decode_toml(table: &Table) -> Result<RawManifest, TomlDecodeError> {
    let mut json = TomlJson::default();
    json.table(table)?;
    decode_json(&json.text).map_err(|error| {
        // The error's position is in the JSON text made here, which the writer never saw: name
        // the TOML that text came from instead.
        let position = format!(" at line {} column {}", error.line(), error.column());
        let message = error.to_string();
        TomlDecodeError {
            path: json.path_at(error.column().saturating_sub(1)),
            message: message
                .strip_suffix(&position)
                .map_or_else(|| message.clone(), str::to_owned),
        }
    })
}

/// JSON text on one line for a TOML table, with the TOML path of each key, value and container
/// end by its offset in that text.
#[derive(Default)]
struct TomlJson {
    text: String,
    path: Vec<String>,
    marks: Vec<(usize, Vec<String>)>,
}

impl TomlJson {
    fn path_at(&self, offset: usize) -> Vec<String> {
        let after = self.marks.partition_point(|(start, _)| *start <= offset);
        after
            .checked_sub(1)
            .map(|index| self.marks[index].1.clone())
            .unwrap_or_default()
    }

    fn mark(&mut self) {
        self.marks.push((self.text.len(), self.path.clone()));
    }

    fn table(&mut self, table: &Table) -> Result<(), TomlDecodeError> {
        self.object(
            table.iter().filter(|(_, item)| !item.is_none()),
            |json, item| json.item(item),
        )
    }

    fn item(&mut self, item: &Item) -> Result<(), TomlDecodeError> {
        match item {
            Item::None => Ok(()),
            Item::Value(value) => self.value(value),
            Item::Table(table) => self.table(table),
            Item::ArrayOfTables(tables) => self.array(tables.iter(), Self::table),
        }
    }

    fn value(&mut self, value: &Value) -> Result<(), TomlDecodeError> {
        self.mark();
        match value {
            Value::String(text) => self.string(text.value()),
            Value::Integer(integer) => {
                let _ = write!(self.text, "{}", integer.value());
            }
            Value::Boolean(boolean) => {
                let _ = write!(self.text, "{}", boolean.value());
            }
            Value::Float(float) if float.value().is_finite() => {
                let _ = write!(self.text, "{:?}", float.value());
            }
            // JSON has no spelling for these. Schema sources report them first, with their own
            // diagnostic, so this only keeps the text valid JSON for any other caller.
            Value::Float(_) => return Err(self.refuse("a schema has no infinite or NaN numbers")),
            Value::Datetime(_) => return Err(self.refuse("a schema has no date or time values")),
            Value::Array(array) => return self.array(array.iter(), Self::value),
            Value::InlineTable(table) => return self.object(table.iter(), Self::value),
        }
        Ok(())
    }

    fn object<'a, T: 'a>(
        &mut self,
        entries: impl Iterator<Item = (&'a str, &'a T)>,
        mut write: impl FnMut(&mut Self, &'a T) -> Result<(), TomlDecodeError>,
    ) -> Result<(), TomlDecodeError> {
        self.text.push('{');
        for (index, (key, entry)) in entries.enumerate() {
            if index > 0 {
                self.text.push(',');
            }
            self.path.push(key.to_owned());
            self.mark();
            self.string(key);
            self.text.push(':');
            write(self, entry)?;
            self.path.pop();
        }
        self.mark();
        self.text.push('}');
        Ok(())
    }

    fn array<'a, T: 'a>(
        &mut self,
        elements: impl Iterator<Item = &'a T>,
        mut write: impl FnMut(&mut Self, &'a T) -> Result<(), TomlDecodeError>,
    ) -> Result<(), TomlDecodeError> {
        self.text.push('[');
        for (index, element) in elements.enumerate() {
            if index > 0 {
                self.text.push(',');
            }
            self.path.push(format!("[{index}]"));
            write(self, element)?;
            self.path.pop();
        }
        self.mark();
        self.text.push(']');
        Ok(())
    }

    fn string(&mut self, text: &str) {
        self.text
            .push_str(&serde_json::Value::from(text).to_string());
    }

    fn refuse(&self, message: &str) -> TomlDecodeError {
        TomlDecodeError {
            path: self.path.clone(),
            message: message.to_owned(),
        }
    }
}
