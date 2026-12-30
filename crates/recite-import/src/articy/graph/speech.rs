//! Resolves a fragment's spoken text and speaker.
use crate::ImportError;
use crate::builder::{Builder, plain_text};
use crate::diagnostics::ImportIssue;

use super::{Graph, Node, Translation, at, has_text};

impl<'a> Node<'a> {
    pub(in crate::articy) fn translation(&self, key: &'a str, locale: &str) -> Option<&'a str> {
        self.package
            .texts
            .get(key)?
            .get(locale)?
            .get("Text")?
            .as_str()
            .filter(|text| !text.trim().is_empty())
    }

    fn check_translations(
        &self,
        key: &'a str,
        languages: &[&str],
        builder: &mut Builder<'_>,
    ) -> Result<(), ImportError> {
        for &language in languages {
            let detail = match self.translation(key, language) {
                Some(text) if plain_text(text) => continue,
                Some(_) => "Expected a nonempty single-line plain-text translation.",
                None => "Translation is missing or is not a string.",
            };
            let pointer = format!(
                "/{}/{}",
                key.replace('~', "~0").replace('/', "~1"),
                language
            );
            let provenance = at(
                self.package.texts_file.unwrap_or(self.package.file),
                &pointer,
                self.id(),
            );
            builder.issue(
                ImportIssue::Unsupported,
                provenance,
                "localisation",
                format!("{detail} Recite will use its normal locale fallback."),
            )?;
        }
        Ok(())
    }
}

impl<'a> Graph<'a> {
    pub(super) fn line(
        &self,
        node: &'a Node<'a>,
        languages: &[&str],
        builder: &mut Builder<'_>,
        translations: &mut Vec<Translation<'a>>,
    ) -> Result<(), ImportError> {
        let props = node.props();
        let speaker = match props
            .speaker
            .as_deref()
            .filter(|id| !matches!(*id, "" | "0x0000000000000000"))
        {
            Some(id) => match self.speakers.get(id) {
                Some(name) => Some(name.as_str()),
                None => {
                    builder.issue(
                        ImportIssue::Invalid,
                        node.at("/Properties/Speaker"),
                        "speaker",
                        format!("Speaker `{id}` does not resolve to an entity."),
                    )?;
                    return Ok(());
                }
            },
            None => None,
        };
        for (value, property, detail) in [
            (
                &props.menu_text,
                "MenuText",
                "Menu text was left out. Recreate it as choice text where the original flow presents this fragment as an option.",
            ),
            (
                &props.stage_directions,
                "StageDirections",
                "Stage directions were left out. Record them as metadata or a schema effect.",
            ),
        ] {
            if has_text(value.as_deref()) {
                builder.issue(
                    ImportIssue::Loss,
                    node.at(&format!("/Properties/{property}")),
                    property,
                    detail,
                )?;
            }
        }
        let Some(key) = props.text.as_deref().filter(|text| !text.is_empty()) else {
            builder.issue(
                ImportIssue::Unsupported,
                node.at("/Properties/Text"),
                "text",
                "The dialogue fragment has no text.",
            )?;
            return Ok(());
        };
        let technical = props.technical_name.as_deref();
        let is_key = node.package.texts_file.is_some()
            || key
                .rsplit_once('.')
                .is_some_and(|(name, field)| Some(name) == technical && field == "Text");
        let text = if is_key {
            let Some(text) = node.translation(key, languages[0]) else {
                builder.issue(
                    ImportIssue::Invalid,
                    node.at("/Properties/Text"),
                    "localisation",
                    format!(
                        "Missing base-language text for `{key}` in `{}`.",
                        languages[0]
                    ),
                )?;
                return Ok(());
            };
            node.check_translations(key, &languages[1..], builder)?;
            translations.push(Translation { node, key });
            text
        } else {
            key
        };
        builder.line(text, speaker, Some(node.id()), node.at("/Properties/Text"))
    }
}
