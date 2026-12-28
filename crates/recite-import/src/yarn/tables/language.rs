//! One language's translations, from any number of tables.
use std::collections::BTreeMap;

use recite_core::markup::DeclaredTags;
use recite_core::po::{
    NewTranslation, PoDiagnosticKind, PoDocument, PoParseError, PotDocument, PotEntry,
    speaker_context,
};
use recite_core::schema::ProjectSchema;

use super::lines::TranslatedLine;
use super::{Place, speaker};
use crate::diagnostics::ImportIssue;
use crate::plurals::Forms;
use crate::script::text::{Tags, Text};
use crate::yarn::text::read_category;
use crate::yarn::units;
use crate::{ImportError, ImportItem, ImportedCatalog, catalogs};

pub(super) struct Language<'a> {
    pub(super) tag: &'a str,
    /// Unknown for a language that Recite has no plural rule for.
    forms: Option<Forms>,
    /// By the line's ID in Recite.
    lines: BTreeMap<String, Translation>,
    /// What each speaker is called, by the name in the scripts.
    names: BTreeMap<String, SpeakerName>,
}

struct Translation {
    /// One for each of the language's plural texts.
    texts: Vec<Text>,
    is_outdated: bool,
    place: Place,
}

struct SpeakerName {
    translated: String,
    place: Place,
}

impl<'a> Language<'a> {
    pub(super) fn new(tag: &'a str) -> Self {
        Self {
            tag,
            forms: Forms::of(tag),
            lines: BTreeMap::new(),
            names: BTreeMap::new(),
        }
    }

    pub(super) fn add(
        &mut self,
        line: &TranslatedLine<'_>,
        place: Place,
        items: &mut Vec<ImportItem>,
    ) -> Result<(), ImportError> {
        let categories = self
            .forms
            .as_ref()
            .map_or(&["other"][..], |forms| &forms.categories);
        let Said {
            texts,
            speaker,
            source_has_plural,
        } = match Said::read(line, categories) {
            Ok(read) => read,
            Err(problem) => return place.report(ImportIssue::Unsupported, problem, items),
        };
        let has_plural = texts.iter().any(|text| text.plural.is_some());
        let problem = if has_plural && !source_has_plural {
            Some(
                "This translation's line isn't a plural. Make it one, then import the story again."
                    .into(),
            )
        } else if has_plural && self.forms.is_none() {
            Some(format!(
                "Recite doesn't include a plural rule for `{}`. Add a `Plural-Forms` header to its \
                 catalogue, then add this translation.",
                self.tag
            ))
        } else {
            None
        };
        if let Some(problem) = problem {
            return place.report(ImportIssue::Unsupported, problem, items);
        }
        if let Some((original, translated)) = &speaker {
            self.name(original, translated, &place, items)?;
        }
        self.lines.entry(line.id.to_owned()).or_insert(Translation {
            texts,
            is_outdated: line.is_outdated,
            place,
        });
        Ok(())
    }

    /// Notes that a translation calls the speaker of its line `translated`.
    fn name(
        &mut self,
        original: &str,
        translated: &str,
        place: &Place,
        items: &mut Vec<ImportItem>,
    ) -> Result<(), ImportError> {
        let known = self.names.entry(original.to_owned());
        let known = known.or_insert_with(|| SpeakerName {
            translated: translated.to_owned(),
            place: place.clone(),
        });
        if known.translated != translated {
            let detail = format!(
                "`{original}` is already called `{}` in `{}`. Use one name for each speaker, \
                 then import the story again.",
                known.translated, self.tag
            );
            place.report(ImportIssue::Loss, detail, items)?;
        }
        Ok(())
    }

    /// Gives each speaker with another name in this language a display name to translate, or
    /// reports the ones that `given`, the project's own schema, has none for.
    pub(super) fn name_speakers(
        &self,
        given: Option<&ProjectSchema>,
        inferred: Option<&mut ProjectSchema>,
        items: &mut Vec<ImportItem>,
    ) -> Result<(), ImportError> {
        let renamed = |(original, name): &(&String, &SpeakerName)| **original != name.translated;
        let names = self.names.iter().filter(renamed);
        if let (None, Some(schema)) = (given, inferred) {
            for (original, _) in names {
                let id = speaker(schema, original).map(|(id, _)| id.to_owned());
                if let Some(speaker) = id.and_then(|id| schema.speakers.get_mut(&id)) {
                    speaker.display_name = Some(original.clone());
                }
            }
            return Ok(());
        }
        for (original, name) in names {
            let speaker = given.and_then(|schema| speaker(schema, original));
            if speaker.and_then(|(_, display_name)| display_name).is_none() {
                let detail = format!(
                    "Your schema doesn't set a `display_name` for `{original}`. Add one, then \
                     import the story again to translate it as `{}`.",
                    name.translated
                );
                name.place.report(ImportIssue::Loss, detail, items)?;
            }
        }
        Ok(())
    }

    pub(super) fn catalog(
        &self,
        template: &PotDocument,
        schema: Option<&ProjectSchema>,
        items: &mut Vec<ImportItem>,
    ) -> Result<ImportedCatalog, ImportError> {
        let entries = template.entries.iter();
        let entries = entries.map(|entry| (entry.context.as_str(), entry));
        let entries = entries.collect::<BTreeMap<_, _>>();
        let tags = schema.map(DeclaredTags::from).unwrap_or_default();
        let header = self.forms.as_ref().map(|forms| forms.header);
        let mut texts = BTreeMap::new();
        for (id, line) in &self.lines {
            let Some(entry) = entries.get(id.as_str()) else {
                continue;
            };
            let forms = if entry.plural_source_text.is_some() {
                line.texts.as_slice()
            } else {
                &line.texts[..1]
            };
            let translation = NewTranslation {
                forms: forms.iter().map(|text| text.text.as_str()).collect(),
                is_fuzzy: line.is_outdated,
            };
            if let Err(error) = check(entry, header, &translation, &tags) {
                line.place
                    .report(ImportIssue::Unsupported, advice(&error), items)?;
                continue;
            }
            texts.insert(entry.context.as_str(), translation);
        }
        let speakers = self.names.iter().filter_map(|(original, name)| {
            let (id, _) = speaker(schema?, original)?;
            let (context, _) = entries.get_key_value(speaker_context(id).as_str())?;
            let is_renamed = *original != name.translated;
            is_renamed.then(|| {
                let translation = NewTranslation {
                    forms: vec![name.translated.as_str()],
                    is_fuzzy: false,
                };
                (*context, translation)
            })
        });
        texts.extend(speakers);
        Ok(catalogs::catalog(template, self.tag, header, &texts))
    }
}

/// What a translation says.
struct Said {
    /// One for each category.
    texts: Vec<Text>,
    /// What the line and its translation call the speaker.
    speaker: Option<(String, String)>,
    source_has_plural: bool,
}

impl Said {
    fn read(line: &TranslatedLine<'_>, categories: &[&'static str]) -> Result<Self, String> {
        let translation = line.translation.as_ref().map_err(String::clone)?;
        let tags = Tags::default();
        let (original, source) = units::speaker(&line.source)?;
        // Without a speaker to translate, a colon is part of the text.
        let (translated, translation) = match original {
            Some(_) => units::speaker(translation)?,
            None => (None, translation.as_slice()),
        };
        let texts = categories.iter();
        let texts = texts.map(|category| read_category(translation, category, &tags));
        Ok(Self {
            texts: texts.collect::<Result<_, _>>()?,
            speaker: original.zip(translated),
            source_has_plural: read_category(source, "other", &tags)?.plural.is_some(),
        })
    }
}

/// Whether `translation` can be in a catalogue as a translation of `entry`.
fn check(
    entry: &PotEntry,
    header: Option<&str>,
    translation: &NewTranslation<'_>,
    tags: &DeclaredTags,
) -> Result<(), PoParseError> {
    let alone = PotDocument {
        entries: vec![entry.clone()],
    };
    let texts = BTreeMap::from([(entry.context.as_str(), translation.clone())]);
    let catalog = alone.to_po_string("", header, &texts);
    PoDocument::parse_with_tags("", catalog, tags.clone()).map(drop)
}

fn advice(error: &PoParseError) -> String {
    match error.kind() {
        PoDiagnosticKind::PlaceholderMismatch(_) => {
            "This translation doesn't use the same variables as its line. Use each one as often \
             as the line does, then import the story again."
                .to_owned()
        }
        PoDiagnosticKind::MarkupUnknownTag(tag)
        | PoDiagnosticKind::MarkupUnbalancedTag(tag)
        | PoDiagnosticKind::MarkupMissingTag(tag)
        | PoDiagnosticKind::MarkupAttributeChange { tag, .. } => format!(
            "This translation doesn't use the tag `{tag}` as its line does. Match the line, then \
             import the story again."
        ),
        _ => error.to_string(),
    }
}
