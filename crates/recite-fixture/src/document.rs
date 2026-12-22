//! Writing answers into a fixture file, keeping the comments and layout around them.

use std::fmt::{self, Write as _};
use std::path::Path;

use recite_core::{ChoiceId, ScalarValue};
use recite_runtime::ConditionValue;
use serde::de::Error as _;
use toml_edit::{Array, DocumentMut, Item, RawString, Table, Value, value};

use crate::error::FixtureLoadError;
use crate::fixture::RuntimeFixture;
use crate::take::Take;

const LINE_WIDTH: usize = 100;
const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Debug, Default)]
pub struct FixtureDocument {
    fixture: RuntimeFixture,
    toml: DocumentMut,
    marked: bool,
    carriage_returns: bool,
}

impl FixtureDocument {
    pub fn parse(path: &Path, source: &str) -> Result<Self, FixtureLoadError> {
        let fixture = RuntimeFixture::parse(path, source)?;
        let toml = source
            .parse::<DocumentMut>()
            .map_err(|error| FixtureLoadError::Toml {
                path: path.to_owned(),
                source: toml::de::Error::custom(error),
            })?;
        Ok(Self {
            fixture,
            toml,
            marked: source.starts_with(BYTE_ORDER_MARK),
            carriage_returns: source.contains("\r\n"),
        })
    }

    pub fn record(&mut self, take: &Take) {
        self.list_replies(&take.replies);
        for (query, answers) in &take.conditions {
            self.answer_condition(query, answers);
        }
        if take.acknowledged {
            self.acknowledge_blocking();
        }
    }

    pub fn name_scene(&mut self, scene: &str) {
        if self.fixture.scene() != Some(scene) {
            self.set_dialogue("scene", value(scene));
        }
    }

    pub fn list_replies(&mut self, replies: &[ChoiceId]) {
        if replies.is_empty() {
            if let Some(dialogue) = self
                .toml
                .get_mut("dialogue")
                .and_then(Item::as_table_like_mut)
            {
                dialogue.remove("choices");
            }
        } else if !self.fixture.replies.lists(replies) {
            self.set_dialogue("choices", value(list(replies)));
        }
        // Removed only now, as the table may have headed the file and handed over its comment.
        let comments = match self.toml.remove("choices") {
            Some(Item::Table(keyed)) => comments_of(&keyed),
            _ => return,
        };
        if !comments.is_empty()
            && let Some(dialogue) = self.toml.get_mut("dialogue").and_then(Item::as_table_mut)
            && let Some(mut key) = dialogue.key_mut("choices")
        {
            key.leaf_decor_mut().set_prefix(comments);
        }
    }

    /// Writes the values `query` was given, one for each time it was checked. A value already
    /// written that gives the same answers stays as it is.
    pub fn answer_condition(&mut self, query: &str, answers: &[ConditionValue]) {
        if self
            .fixture
            .conditions
            .get(query)
            .is_some_and(|supplied| supplied.gives(answers))
        {
            return;
        }
        let mut values = answers.iter().map(condition_value);
        let answer = match (values.next(), values.next()) {
            (None, _) => return,
            (Some(only), None) => only,
            (Some(first), Some(second)) => {
                Value::Array([first, second].into_iter().chain(values).collect())
            }
        };
        self.set("conditions", query, Item::Value(answer));
    }

    pub fn acknowledge_blocking(&mut self) {
        if !self.fixture.effects.auto_ack_blocking {
            self.set("effects", "auto_ack_blocking", value(true));
        }
    }

    pub fn give_value(&mut self, name: &str, scalar: &ScalarValue) {
        let (kind, scalar) = match scalar {
            ScalarValue::String(value) => ("string", Value::from(value.as_str())),
            ScalarValue::Integer(value) => ("int", Value::from(*value)),
            ScalarValue::Float(value) => ("float", Value::from(*value)),
            ScalarValue::Boolean(value) => ("bool", Value::from(*value)),
        };
        let tagged = Value::InlineTable([(kind, scalar)].into_iter().collect());
        self.set("interpolation_values", name, Item::Value(tagged));
    }

    fn set_dialogue(&mut self, key: &str, item: Item) {
        let headed = self
            .toml
            .get("dialogue")
            .is_some_and(|item| item.as_table().is_none_or(|table| !table.is_implicit()));
        if !headed {
            place_first(self.toml.as_table_mut(), "dialogue");
        }
        self.set("dialogue", key, item);
        if let Some(table) = self.toml.get_mut("dialogue").and_then(Item::as_table_mut) {
            let rank = |key: &str| match key {
                "scene" => 0,
                "choices" => 1,
                _ => 2,
            };
            table.sort_values_by(|left, _, right, _| rank(left).cmp(&rank(right)));
        }
    }

    fn set(&mut self, section: &str, key: &str, item: Item) {
        let section = self
            .toml
            .entry(section)
            .or_insert_with(|| Item::Table(Table::new()));
        if let Some(table) = section.as_table_like_mut() {
            table.insert(key, item);
        }
    }
}

impl fmt::Display for FixtureDocument {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.toml.to_string();
        if self.marked && !text.starts_with(BYTE_ORDER_MARK) {
            formatter.write_char(BYTE_ORDER_MARK)?;
        }
        if self.carriage_returns {
            // The parser reads every line ending as a plain newline.
            return formatter.write_str(&text.replace('\n', "\r\n"));
        }
        formatter.write_str(&text)
    }
}

fn condition_value(answer: &ConditionValue) -> Value {
    match answer {
        ConditionValue::Bool(answer) => Value::from(*answer),
        ConditionValue::EnumVariant(variant) => {
            Value::InlineTable([("enum", variant.as_str())].into_iter().collect())
        }
    }
}

fn list(replies: &[ChoiceId]) -> Array {
    let mut array = replies.iter().map(ChoiceId::as_str).collect::<Array>();
    if format!("choices = {array}").len() > LINE_WIDTH {
        for entry in array.iter_mut() {
            entry.decor_mut().set_prefix("\n    ");
        }
        array.set_trailing("\n");
        array.set_trailing_comma(true);
    }
    array
}

fn comments_of(table: &Table) -> String {
    let mut comments = String::new();
    let mut keep = |text: Option<&RawString>| {
        let lines = text.and_then(RawString::as_str).unwrap_or_default().lines();
        for line in lines.map(str::trim).filter(|line| line.starts_with('#')) {
            comments.push_str(line);
            comments.push('\n');
        }
    };
    keep(table.decor().prefix());
    keep(table.decor().suffix());
    for (key, item) in table {
        keep(table.key(key).and_then(|key| key.leaf_decor().prefix()));
        keep(item.as_value().and_then(|value| value.decor().suffix()));
    }
    comments
}

/// Gives `root` a `[key]` table in the place of its first table, which hands over the comments
/// above it, as they introduce the file.
fn place_first(root: &mut Table, key: &str) {
    let first = root
        .iter_mut()
        .filter_map(|(_, item)| item.as_table_mut())
        .filter(|table| table.position().is_some())
        .min_by_key(|table| table.position());
    let (position, leading) = match first {
        Some(first) => {
            let leading = first
                .decor()
                .prefix()
                .and_then(RawString::as_str)
                .unwrap_or_default()
                .to_owned();
            first.decor_mut().set_prefix("\n");
            (first.position().map(|position| position - 1), leading)
        }
        None => (Some(-1), String::new()),
    };
    let table = root.entry(key).or_insert_with(|| Item::Table(Table::new()));
    if let Some(table) = table.as_table_mut() {
        table.set_implicit(false);
        table.set_dotted(false);
        table.set_position(position);
        table.decor_mut().set_prefix(leading);
    }
}
