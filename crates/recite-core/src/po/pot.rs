use std::collections::BTreeMap;
use std::fmt::Write;

use super::PluralRule;
use super::escape::push_escaped;
use super::refresh::base_context;

/// A translation to put in a new catalogue.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NewTranslation<'a> {
    /// The text, or each of a plural's.
    pub forms: Vec<&'a str>,
    /// Whether it's of earlier source text, so the game doesn't play it.
    pub is_fuzzy: bool,
}

/// Deterministic gettext POT extraction output.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PotDocument {
    pub entries: Vec<PotEntry>,
}

impl PotDocument {
    #[must_use]
    pub fn to_pot_string(&self) -> String {
        let mut output = String::new();

        for (index, entry) in self.entries.iter().enumerate() {
            if index > 0 {
                output.push('\n');
            }

            entry.write(
                &mut output,
                &entry.context,
                &NewTranslation::default(),
                TEMPLATE_PLURAL_FORMS,
            );
        }

        output
    }

    /// A new catalogue in `language`. `texts` has each translation by context, with variants
    /// such as `id&formal` beside `id`. An entry without one is left to translate.
    #[must_use]
    pub fn to_po_string(
        &self,
        language: &str,
        plural_forms: Option<&str>,
        texts: &BTreeMap<&str, NewTranslation<'_>>,
    ) -> String {
        let mut output = "msgid \"\"\nmsgstr \"\"\n".to_owned();
        let headers = [
            Some(("Language", language)),
            Some(("MIME-Version", "1.0")),
            Some(("Content-Type", "text/plain; charset=UTF-8")),
            Some(("Content-Transfer-Encoding", "8bit")),
            plural_forms.map(|rule| ("Plural-Forms", rule)),
        ];
        for (name, value) in headers.into_iter().flatten() {
            push_po_string(&mut output, &format!("{name}: {value}\n"));
            output.push('\n');
        }
        let forms = plural_forms
            .and_then(|rule| PluralRule::parse(rule).ok())
            .map_or(TEMPLATE_PLURAL_FORMS, |rule| rule.forms());
        let mut variants = BTreeMap::<&str, Vec<(&str, &NewTranslation<'_>)>>::new();
        for (context, texts) in texts {
            let base = base_context(context);
            if base != *context {
                variants.entry(base).or_default().push((context, texts));
            }
        }
        let untranslated = NewTranslation::default();
        for entry in &self.entries {
            let context = entry.context.as_str();
            let own = texts.get(context).unwrap_or(&untranslated);
            let variants = variants.get(context).into_iter().flatten().copied();
            for (context, texts) in std::iter::once((context, own)).chain(variants) {
                output.push('\n');
                entry.write(&mut output, context, texts, forms);
            }
        }
        output
    }
}

/// How many forms a template's plural entries have, before a language sets its own.
const TEMPLATE_PLURAL_FORMS: usize = 2;

impl PotEntry {
    /// Writes the entry under `context`, with an empty translation when it has no forms.
    fn write(
        &self,
        output: &mut String,
        context: &str,
        translation: &NewTranslation<'_>,
        plural_forms: usize,
    ) {
        let texts = &translation.forms;
        for comment in &self.comments {
            output.push_str("#. ");
            push_po_comment_text(output, comment);
            output.push('\n');
        }
        if let Some(reference) = &self.reference {
            output.push_str("#: ");
            push_po_reference_text(output, &reference.file);
            let _ = writeln!(output, ":{}:{}", reference.line, reference.column);
        }
        if translation.is_fuzzy {
            output.push_str("#, fuzzy\n");
        }
        output.push_str("msgctxt ");
        push_po_string(output, context);
        output.push_str("\nmsgid ");
        push_po_string(output, &self.source_text);
        output.push('\n');
        let Some(plural_source_text) = &self.plural_source_text else {
            output.push_str("msgstr ");
            push_po_string(output, texts.first().copied().unwrap_or_default());
            output.push('\n');
            return;
        };
        output.push_str("msgid_plural ");
        push_po_string(output, plural_source_text);
        output.push('\n');
        for form in 0..plural_forms.max(texts.len()) {
            let _ = write!(output, "msgstr[{form}] ");
            push_po_string(output, texts.get(form).copied().unwrap_or_default());
            output.push('\n');
        }
    }
}

/// One gettext entry extracted from Recite source or project schema content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PotEntry {
    pub context: String,
    pub source_text: String,
    pub plural_source_text: Option<String>,
    pub comments: Vec<String>,
    pub reference: Option<PotReference>,
}

/// Source location attached to a POT entry when available.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PotReference {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

fn push_po_string(output: &mut String, value: &str) {
    output.push('"');
    push_escaped(output, value);
    output.push('"');
}

fn push_po_comment_text(output: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '\n' | '\r' | '\t' => output.push(' '),
            character if character.is_control() => output.push(' '),
            character => output.push(character),
        }
    }
}

fn push_po_reference_text(output: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '\n' | '\r' | '\t' | ':' => output.push('_'),
            character if character.is_control() => output.push('_'),
            character => output.push(character),
        }
    }
}
