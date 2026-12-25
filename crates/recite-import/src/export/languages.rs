//! A project's translations, by language.
use recite_core::po::{PlayableTranslation, PlayableTranslations, PluralRule, speaker_context};
use recite_core::{SourcePosition, SourceSpan};

use super::{ExportCatalog, ExportFamily, ExportIssue, ExportRequest, Finding};

pub(super) struct Language<'a> {
    /// A BCP 47 tag.
    pub(super) tag: String,
    pub(super) catalogs: Vec<Catalog<'a>>,
}

pub(super) struct Catalog<'a> {
    pub(super) path: &'a str,
    pub(super) playable: PlayableTranslations<'a>,
    /// Its header's rule for `rule`.
    pub(super) plural_forms: Option<&'a str>,
    /// How it picks a plural's text, unless its header doesn't say.
    pub(super) rule: Option<PluralRule>,
}

/// A line's or choice's translation in one catalogue.
pub(super) struct Translated<'c, 'a> {
    pub(super) forms: &'c [&'a str],
    pub(super) catalog: &'c Catalog<'a>,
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
        let playable = PlayableTranslations::of(document);
        if request.family != ExportFamily::Json {
            for (base, translation) in playable.iter() {
                let context = translation.entry().context().unwrap_or_default();
                if context != base {
                    findings.push(Finding {
                        issue: ExportIssue::LeftOut,
                        span: position(path, translation),
                        detail: format!(
                            "`{context}`. Only one translation of `{base}` can be exported."
                        ),
                    });
                }
            }
        }
        let catalog = Catalog {
            path,
            playable,
            plural_forms: document.plural_forms(),
            rule: document
                .plural_forms()
                .and_then(|forms| PluralRule::parse(forms).ok()),
        };
        match languages
            .iter_mut()
            .find(|language| language.tag.eq_ignore_ascii_case(&tag))
        {
            Some(language) => language.catalogs.push(catalog),
            None => languages.push(Language {
                tag,
                catalogs: vec![catalog],
            }),
        }
    }
    languages
}

fn position(path: &str, translation: &PlayableTranslation<'_>) -> SourceSpan {
    let position = u32::try_from(translation.entry().line())
        .ok()
        .and_then(|line| SourcePosition::new(line, 1).ok())
        .unwrap_or(SourcePosition::START);
    SourceSpan::point(path, position)
}

impl<'a> Language<'a> {
    /// The name shown for a speaker, translated if it can be.
    pub(super) fn speaker_name<'n>(&self, id: &str, name: &'n str) -> &'n str
    where
        'a: 'n,
    {
        let context = speaker_context(id);
        self.catalogs
            .iter()
            .find_map(|catalog| catalog.playable.get(&context, [name]))
            .and_then(|translation| translation.forms().first().copied())
            .unwrap_or(name)
    }

    /// The translations of a line or choice, the one that decides it first.
    pub(super) fn translations<'c>(
        &'c self,
        id: &'c str,
        source: &'c [&'c str],
    ) -> impl Iterator<Item = Translated<'c, 'a>> {
        self.catalogs.iter().filter_map(move |catalog| {
            let translation = catalog.playable.get(id, source.iter().copied())?;
            Some(Translated {
                forms: translation.forms(),
                catalog,
                span: position(catalog.path, translation),
            })
        })
    }
}
