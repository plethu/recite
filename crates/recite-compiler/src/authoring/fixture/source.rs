use std::ops::Range;
use std::sync::Arc;

use recite_core::SourceLineIndex;
use recite_core::project::ProjectScene;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::super::edit::SourceRange;

/// The scene and choice IDs written in a fixture file. A file that is not valid TOML, as when its
/// author is halfway through a string, gives what can still be read.
#[derive(Clone, Debug)]
pub struct FixtureSource {
    scene: Option<WrittenId>,
    choices: Vec<WrittenId>,
    lines: SourceLineIndex,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WrittenId {
    pub id: String,
    /// The ID between its quotes.
    pub range: SourceRange,
}

impl FixtureSource {
    #[must_use]
    pub fn read(text: impl Into<Arc<str>>) -> Self {
        let lines = SourceLineIndex::new(text);
        let (file, _) = DeTable::parse_recoverable(lines.source());
        let file = file.get_ref();
        let dialogue = table(file, "dialogue");
        let mut choices = Vec::new();
        if let Some(listed) = dialogue.and_then(|dialogue| dialogue.get("choices")) {
            collect(listed, &lines, &mut choices);
        }
        for keyed in table(file, "choices").into_iter().flat_map(DeTable::values) {
            collect(keyed, &lines, &mut choices);
        }
        choices.sort_by_key(|choice| choice.range.start());
        let mut scene = Vec::new();
        if let Some(named) = dialogue.and_then(|dialogue| dialogue.get("scene"))
            && named.get_ref().is_str()
        {
            collect(named, &lines, &mut scene);
        }
        let scene = scene.pop();
        Self {
            scene,
            choices,
            lines,
        }
    }

    #[must_use]
    pub fn choices(&self) -> &[WrittenId] {
        &self.choices
    }

    #[must_use]
    pub const fn source_index(&self) -> &SourceLineIndex {
        &self.lines
    }

    /// The `[dialogue] scene` written in the fixture.
    #[must_use]
    pub const fn scene(&self) -> Option<&WrittenId> {
        self.scene.as_ref()
    }

    /// The scene the fixture runs: the one it names, or a project's only one.
    #[must_use]
    pub fn scene_in<'scenes>(
        &self,
        scenes: &'scenes [ProjectScene],
    ) -> Option<&'scenes ProjectScene> {
        match (&self.scene, scenes) {
            (Some(named), _) => scenes.iter().find(|scene| scene.id == named.id),
            (None, [only]) => Some(only),
            (None, _) => None,
        }
    }

    /// The text with every `from` written as `to`, or `None` when the fixture never lists it.
    #[must_use]
    pub fn renamed(&self, from: &str, to: &str) -> Option<String> {
        let mut text = self.lines.source().to_owned();
        let mut renamed = false;
        for choice in self.choices.iter().rev().filter(|choice| choice.id == from) {
            let (Some(start), Some(end)) = (
                self.lines.byte_offset(choice.range.start()),
                self.lines.byte_offset(choice.range.end()),
            ) else {
                continue;
            };
            text.replace_range(start..end, to);
            renamed = true;
        }
        renamed.then_some(text)
    }
}

fn table<'table, 'text>(file: &'table DeTable<'text>, key: &str) -> Option<&'table DeTable<'text>> {
    file.get(key)?.get_ref().as_table()
}

fn collect(value: &Spanned<DeValue<'_>>, lines: &SourceLineIndex, choices: &mut Vec<WrittenId>) {
    match value.get_ref() {
        DeValue::String(id) => {
            let inner = unquoted(lines.source(), value.span());
            if let (Some(start), Some(end)) = (
                lines.position_for_byte_offset(inner.start),
                lines.position_for_byte_offset(inner.end),
            ) {
                choices.push(WrittenId {
                    id: id.clone().into_owned(),
                    range: SourceRange::new(start, end),
                });
            }
        }
        DeValue::Array(list) => {
            for entry in list {
                collect(entry, lines, choices);
            }
        }
        _ => {}
    }
}

/// `span` without its quotes; a string still being typed may have only the first.
fn unquoted(text: &str, span: Range<usize>) -> Range<usize> {
    let written = text.get(span.clone()).unwrap_or_default();
    let quote = ["\"\"\"", "'''", "\"", "'"]
        .into_iter()
        .find(|quote| written.starts_with(quote) && (quote.len() == 1 || written.len() >= 6))
        .unwrap_or_default();
    let inner = &written[quote.len()..];
    let inner = inner.strip_suffix(quote).unwrap_or(inner);
    let start = span.start + quote.len();
    start..start + inner.len()
}
