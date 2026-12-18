//! The formatter's check on its own output: formatting may change layout and nothing else.

use recite_core::{Diagnostic, DiagnosticSeverity};

/// What the safety check reads from one lowering of a file.
pub(super) struct Lowered {
    pub(super) errors: Vec<Diagnostic>,
    /// The lowered file with every source position blanked. Debug output is the one rendering
    /// that covers the whole model, and positions are all that formatting may move.
    meaning: String,
}

impl Lowered {
    pub(super) fn new(path: &str, source: &str) -> Self {
        let lowered = crate::lower_source_file(path, source);
        let meaning = without_positions(&format!("{:?}", lowered.source_file));
        let errors = lowered
            .diagnostics
            .into_iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .collect();
        Self { errors, meaning }
    }

    /// Whether `formatted`, lowered as `after`, keeps everything `source`, lowered as `self`,
    /// said: the same characters other than layout whitespace, the same model, and no errors.
    pub(super) fn kept_by(&self, after: &Self, source: &str, formatted: &str) -> bool {
        after.errors.is_empty()
            && after.meaning == self.meaning
            && visible(source).eq(visible(formatted))
    }
}

/// The characters that aren't layout: the parser reads only spaces, tabs and line breaks as
/// layout, so any other whitespace is content.
fn visible(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .filter(|character| !matches!(character, ' ' | '\t' | '\r' | '\n'))
}

fn without_positions(debug: &str) -> String {
    const POSITION: &str = "SourcePosition {";
    let mut blanked = String::with_capacity(debug.len());
    let mut rest = debug;
    while let Some(start) = rest.find(POSITION) {
        let Some(length) = rest[start..].find('}') else {
            break;
        };
        blanked.push_str(&rest[..start]);
        blanked.push_str("SourcePosition");
        rest = &rest[start + length + 1..];
    }
    blanked.push_str(rest);
    blanked
}

#[cfg(test)]
mod tests;
