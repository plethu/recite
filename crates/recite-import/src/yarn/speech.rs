//! Yarn's lines and options as Recite lines and choices.
use std::borrow::Cow;

use recite_core::ast::InterpolationType;

use super::lower::{Lowering, Next};
use super::syntax::{Choice, Said, SourceLine, StatementKind};
use super::text::{self, Text};
use super::{expression, provenance, values};
use crate::ImportError;
use crate::dialogue::Origin;
use crate::dialogue::statements::{ChoiceRecord, LineRecord, Placeholder, Plural};
use crate::dialogue::values::Metadata;

impl<'n, 's> Lowering<'n, '_, 's> {
    pub(super) fn line(
        &mut self,
        at: SourceLine<'s>,
        said: &Said<'s>,
    ) -> Result<Option<LineRecord<'static>>, ImportError> {
        let Some((text, metadata)) = self.said(at, said) else {
            return Ok(None);
        };
        let speaker = match &text.speaker {
            None => None,
            Some(name) => {
                let (id, change) = self.project.speakers.id(name, self.project.schema);
                if let Some(detail) = change {
                    self.change(at, detail);
                }
                Some(id)
            }
        };
        let count = text.plural.as_ref().map(|plural| plural.count.as_str());
        let placeholders = self.placeholders(at, &text.variables, count);
        let count = count.map(|count| {
            let name = self.project.state.count(count);
            self.named(at, count, name)
        });
        let (id, origin) = self.id(at, said)?;
        Ok(Some(LineRecord {
            id: id.into(),
            speaker: speaker.map(Cow::Owned),
            text: text.text.into(),
            plural: text.plural.zip(count).map(|(plural, count)| Plural {
                text: plural.text.into(),
                input: count.into(),
            }),
            placeholders,
            metadata,
            choices: Vec::new(),
            origin,
        }))
    }

    pub(super) fn choice(
        &mut self,
        choice: &'n Choice<'s>,
        next: &Next,
        comments: &mut Vec<&'s str>,
    ) -> Result<Option<ChoiceRecord<'static>>, ImportError> {
        comments.extend(&choice.comments);
        let mut spoken = choice
            .body
            .iter()
            .filter(|statement| !statement.is_comment());
        let direct = match (
            spoken
                .next()
                .map(|statement| (statement.at, &statement.kind)),
            next,
        ) {
            (None, Next::To(target)) => Some(target.clone()),
            (Some((at, StatementKind::Jump(target))), _) => Some(self.target(at, target)),
            (Some((_, StatementKind::Stop)), _) => Some(None),
            _ => None,
        };
        let target =
            match direct {
                Some(target) => {
                    comments.extend(choice.body.iter().filter_map(
                        |statement| match statement.kind {
                            StatementKind::Comment(comment) => Some(comment),
                            _ => None,
                        },
                    ));
                    target
                }
                None => Some(self.block(&choice.body, next).into()),
            };
        let requires = match choice.said.condition {
            None => None,
            Some(source) => {
                let condition = expression::parse(source)
                    .and_then(|expression| values::condition(&expression, self.project));
                match condition {
                    Ok(condition) => Some(condition),
                    Err(detail) => {
                        self.problem(choice.at, detail);
                        None
                    }
                }
            }
        };
        let Some((text, metadata)) = self.said(choice.at, &choice.said) else {
            return Ok(None);
        };
        if let Some(speaker) = &text.speaker {
            let detail = format!("Recite choices have no speaker, so `{speaker}` is left out.");
            self.loss(choice.at, detail);
        }
        if text.plural.is_some() {
            self.problem(choice.at, "Only a line can have a plural in Recite.");
        }
        let placeholders = self.placeholders(choice.at, &text.variables, None);
        let (id, origin) = self.id(choice.at, &choice.said)?;
        Ok(Some(ChoiceRecord {
            id: id.into(),
            text: text.text.into(),
            placeholders,
            metadata,
            requires,
            reason: None,
            echo: None,
            target,
            origin,
        }))
    }

    fn said(&mut self, at: SourceLine<'s>, said: &Said<'s>) -> Option<(Text, Metadata<'static>)> {
        let mut metadata = Metadata::new();
        for hashtag in &said.hashtags {
            let (key, value) = hashtag.split_once(':').unwrap_or((hashtag, "true"));
            match key {
                "line" | "lastline" => {}
                "shadow" => self.problem(at, "Recite can't repeat a line with `#shadow:`."),
                _ => {
                    let schema = self.project.types;
                    if !values::add_metadata(&mut metadata, key, value, schema) {
                        let detail = format!("The hashtag `#{hashtag}` is left out.");
                        self.loss(at, detail);
                    }
                }
            }
        }
        match text::read(said.text, &self.project.tags) {
            Ok(mut text) => {
                for detail in text.losses.drain(..) {
                    self.loss(at, detail);
                }
                Some((text, metadata))
            }
            Err(detail) => {
                self.problem(at, detail);
                None
            }
        }
    }

    fn placeholders(
        &mut self,
        at: SourceLine<'s>,
        variables: &[String],
        count: Option<&str>,
    ) -> Vec<Placeholder<'static>> {
        variables
            .iter()
            .map(|variable| {
                let value_type = if count == Some(variable) {
                    Some(InterpolationType::Integer)
                } else {
                    self.project.state.shown_type(variable)
                };
                let name = self.name(at, variable);
                Placeholder {
                    name: name.clone().into(),
                    input: name.into(),
                    value_type: value_type.map(|value_type| value_type.spelling().into()),
                }
            })
            .collect()
    }

    /// What `variable` is called in Recite.
    fn name(&mut self, at: SourceLine<'s>, variable: &str) -> String {
        let name = self.project.state.name(variable);
        self.named(at, variable, name)
    }

    /// Reports what became of `variable`.
    fn named(
        &mut self,
        at: SourceLine<'s>,
        variable: &str,
        name: Result<String, String>,
    ) -> String {
        match name {
            Ok(name) => {
                if name != variable && !self.project.writes_game_code {
                    self.change(
                        at,
                        format!(
                            "The variable `${variable}` is now `{name}`, so your game has to \
                             supply `{name}`."
                        ),
                    );
                }
                name
            }
            Err(detail) => {
                self.problem(at, detail);
                variable.to_owned()
            }
        }
    }

    fn id(&mut self, at: SourceLine<'s>, said: &Said<'s>) -> Result<(String, Origin), ImportError> {
        let source_id = self.place.source_id;
        let provenance = provenance(source_id, at)?;
        let original = said.line_id();
        if let Some(id) = original
            && !self.project.line_ids.insert(id.to_owned())
        {
            self.problem(at, format!("Another line has `#line:{id}`."));
        }
        let id = self.project.ids.assign(source_id, original, &provenance);
        Ok((
            id.as_str().to_owned(),
            Origin::Text {
                provenance,
                original_id: original.map(str::to_owned),
            },
        ))
    }
}
