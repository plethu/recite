//! PO catalogues for emitted dialogue lines, keyed by their generated IDs.
use std::collections::BTreeMap;

use recite_core::LocaleId;
use recite_core::po::NewTranslation;

use crate::{ImportReport, ImportedProject, catalogs};

use super::graph::Node;

pub(super) struct Translation<'a> {
    pub(super) node: &'a Node<'a>,
    pub(super) key: &'a str,
}

pub(super) fn project(
    report: &ImportReport,
    languages: &[&str],
    translations: &[Translation<'_>],
) -> ImportedProject {
    let language = canonical(languages[0]);
    let ids: BTreeMap<_, _> = report
        .files
        .iter()
        .flat_map(|file| &file.mappings)
        .filter(|mapping| mapping.construct == "line")
        .map(|mapping| {
            (
                mapping.provenance.record_key.as_str(),
                mapping.generated_id.as_str(),
            )
        })
        .collect();
    let template = catalogs::template(None, &report.files);
    let catalogs = languages
        .iter()
        .skip(1)
        .filter_map(|&locale| {
            let template = template.as_ref()?;
            let texts = translations
                .iter()
                .filter_map(|translation| {
                    let id = ids.get(translation.node.id())?;
                    let text = translation
                        .node
                        .translation(translation.key, locale)
                        .filter(|text| crate::builder::plain_text(text))?;
                    Some((
                        *id,
                        NewTranslation {
                            forms: vec![text],
                            is_fuzzy: false,
                        },
                    ))
                })
                .collect::<BTreeMap<_, _>>();
            (!texts.is_empty())
                .then(|| catalogs::catalog(template, &canonical(locale), None, &texts))
        })
        .collect();
    ImportedProject {
        language,
        scenes: Vec::new(),
        schema: None,
        catalogs,
        original_names: None,
    }
}

fn canonical(language: &str) -> String {
    LocaleId::new(language).map_or_else(|_| language.to_owned(), |locale| locale.to_string())
}
