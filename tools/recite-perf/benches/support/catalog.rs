//! Incoming PO rows must not copy all prior translations.
use recite_adapter::ReciteDialogueCatalog;
use recite_core::LocaleId;
use recite_runtime::localisation::{LocaleProvider, TextDomain};
use std::fmt::Write as _;

pub(super) struct Import {
    pub catalog: ReciteDialogueCatalog,
    pub locale: LocaleId,
    pub po: String,
    existing: usize,
}

pub(super) fn prepare(existing: usize) -> Import {
    let locale = LocaleId::new("fr").unwrap_or_else(|error| panic!("locale: {error}"));
    let mut catalog = ReciteDialogueCatalog::new();
    for i in 0..existing {
        catalog
            .insert(&locale, &format!("line_{i}"), "Hello.", "Bonjour.")
            .unwrap_or_else(|error| panic!("valid catalog: {error}"));
    }
    let po = (existing..existing + 100).fold(String::new(), |mut out, i| {
        let _ = write!(
            out,
            "msgctxt \"line_{i}\"\nmsgid \"New line.\"\nmsgstr \"Nouvelle ligne.\"\n\n"
        );
        out
    });
    Import {
        catalog,
        locale,
        po,
        existing,
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the benchmark harness hands each setup value to its teardown by value"
)]
pub(super) fn validate(workload: Import) {
    let locale = &workload.locale;
    for i in 0..workload.existing + 100 {
        let (source, translation) = if i < workload.existing {
            ("Hello.", "Bonjour.")
        } else {
            ("New line.", "Nouvelle ligne.")
        };
        let actual = workload
            .catalog
            .lookup(&format!("line_{i}"), source, TextDomain::Line, locale, None)
            .unwrap_or_else(|error| panic!("valid lookup: {error}"));
        assert_eq!(actual.as_deref(), Some(translation));
    }
}
