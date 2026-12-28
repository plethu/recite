//! Writes an import's translations as PO catalogues.
use std::collections::BTreeMap;

use recite_compiler::compile::CompileInput;
use recite_compiler::pot::{extract_pot, extract_pot_with_schema};
use recite_core::po::{NewTranslation, PotDocument};
use recite_core::schema::ProjectSchema;

use crate::{ImportedCatalog, ImportedSource};

/// Everything in `sources` and `schema` that can be translated.
pub(crate) fn template(
    schema: Option<&ProjectSchema>,
    sources: &[ImportedSource],
) -> Option<PotDocument> {
    let inputs = sources
        .iter()
        .map(|source| CompileInput::new(&source.path, &source.source));
    match schema {
        Some(schema) => extract_pot_with_schema(inputs, schema).catalog,
        None => extract_pot(inputs).catalog,
    }
}

/// The catalogue for `language`, a BCP 47 tag. `texts` has each translation by context.
pub(crate) fn catalog(
    template: &PotDocument,
    language: &str,
    plural_forms: Option<&str>,
    texts: &BTreeMap<&str, NewTranslation<'_>>,
) -> ImportedCatalog {
    ImportedCatalog {
        contents: template.to_po_string(&language.replace('-', "_"), plural_forms, texts),
        language: language.to_owned(),
    }
}
