//! A project's translations, by language.
use recite_core::po::{PlayableTranslations, PluralRule};
use recite_core::{SourcePosition, SourceSpan};

use super::{ExportCatalog, ExportIssue, ExportRequest, Finding};

pub(super) struct Language<'a> {
    /// A BCP 47 tag.
    pub(super) tag: String,
    pub(super) catalogs: Vec<Catalog<'a>>,
}

pub(super) struct Catalog<'a> {
    pub(super) path: &'a str,
    pub(super) playable: PlayableTranslations<'a>,
    /// How it picks a plural's text, unless its header doesn't say.
    pub(super) rule: Option<PluralRule>,
}

/// A line's or choice's translation in one catalogue.
pub(super) struct Translated<'c, 'a> {
    pub(super) forms: &'c [&'a str],
    /// Which of the language's catalogues has it.
    pub(super) catalog: usize,
    pub(super) span: SourceSpan,
}

pub(super) fn languages<'a>(
    request: &ExportRequest<'a>,
    findings: &mut Vec<Finding>,
) -> Vec<Language<'a>> {
    let mut languages = Vec::<Language<'a>>::new();
    for ExportCatalog { path, document } in request.catalogs {
        let Some(tag) = document.language() else {
            findings.push(Finding {
                issue: ExportIssue::LeftOut,
                span: SourceSpan::point(*path, SourcePosition::START),
                detail: "This catalogue has no `Language` header.".to_owned(),
            });
            continue;
        };
        let tag = tag.replace('_', "-");
        let catalog = Catalog {
            path,
            playable: PlayableTranslations::of(document),
            rule: document
                .plural_forms()
                .and_then(|forms| PluralRule::parse(forms).ok()),
        };
        match languages.iter_mut().find(|language| language.tag == tag) {
            Some(language) => language.catalogs.push(catalog),
            None => languages.push(Language {
                tag,
                catalogs: vec![catalog],
            }),
        }
    }
    languages
}

impl<'a> Language<'a> {
    /// The translations of a line or choice, the one that decides it first.
    pub(super) fn translations<'c>(
        &'c self,
        id: &'c str,
        source: &'c [&'c str],
    ) -> impl Iterator<Item = Translated<'c, 'a>> {
        self.catalogs
            .iter()
            .enumerate()
            .filter_map(move |(index, catalog)| {
                let translation = catalog.playable.get(id, source.iter().copied())?;
                let position = u32::try_from(translation.entry().line())
                    .ok()
                    .and_then(|line| SourcePosition::new(line, 1).ok())
                    .unwrap_or(SourcePosition::START);
                Some(Translated {
                    forms: translation.forms(),
                    catalog: index,
                    span: SourceSpan::point(catalog.path, position),
                })
            })
    }
}
