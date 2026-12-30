//! A script's lines and options as Recite lines and choices.
use crate::guidance::Advice;
use std::borrow::Cow;

use recite_core::ast::InterpolationType;

use super::lower::{Lowering, Next, comment};
use super::syntax::{Choice, Said, SourceLine, Statement, StatementKind};
use super::text::Text;
use super::{provenance, values};
use crate::dialogue::Origin;
use crate::dialogue::statements::{
    ChoiceRecord, Echo, LineRecord, Placeholder, Plural, Statement as Record,
};
use crate::dialogue::values::Metadata;
use crate::{ImportError, SourceFamily};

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

    /// The choice for an option, or none when it can't be converted. Comments go in `notes`.
    pub(super) fn choice(
        &mut self,
        choice: &'n Choice<'s>,
        next: &Next,
        notes: &mut Vec<Record<'static>>,
    ) -> Result<Option<ChoiceRecord<'static>>, ImportError> {
        notes.extend(choice.comments.iter().copied().map(comment));
        let first_problem = self.lowered.problems.len();
        let Some(mut record) = self.attempt(|lowering| lowering.offered(choice))? else {
            if let Some(problem) = self.lowered.problems.get_mut(first_problem) {
                problem.choice_remedy = Some(self.project.tool.choice_remedy);
            }
            notes.push(self.todo(choice.at, choice.last)?);
            if let Next::To(Some(target)) = next
                && choice.completes()
            {
                notes.push(comment(&format!("-> {target}")));
            }
            self.keep_labels(&choice.body, next)?;
            return Ok(None);
        };
        let first = choice
            .body
            .iter()
            .position(|statement| !statement.is_comment());
        let direct = match (first.map(|first| &choice.body[first]), next) {
            (None, Next::To(target)) => Some(target.clone()),
            (Some(statement), _) => match statement.kind {
                // A block of its own can say what's wrong with any other jump.
                StatementKind::Jump(ref target) => {
                    let block = self.project.blocks.resolve(self.place.file, target);
                    block.ok().flatten().map(|block| Some(block.into()))
                }
                StatementKind::Stop => Some(None),
                _ => None,
            },
            _ => None,
        };
        record.target = match direct {
            Some(target) => {
                let (before, after) = choice.body.split_at(first.map_or(0, |first| first + 1));
                notes.extend(before.iter().filter_map(Statement::comment).map(comment));
                notes.extend(self.after_jump(after, next)?);
                target
            }
            None => Some(self.block(&choice.body, next)?.into()),
        };
        Ok(Some(record))
    }

    /// The choice for an option, with nowhere to go yet.
    fn offered(
        &mut self,
        choice: &Choice<'s>,
    ) -> Result<Option<ChoiceRecord<'static>>, ImportError> {
        let said = match &choice.said {
            Ok(said) => said,
            Err(problem) => {
                self.problem(choice.at, problem.clone());
                return Ok(None);
            }
        };
        let requires = match &said.condition {
            None => None,
            Some(condition) => {
                let condition = condition.as_ref().map_err(Advice::clone);
                let condition =
                    condition.and_then(|condition| values::condition(condition, self.project));
                match condition {
                    Ok(condition) => Some(condition),
                    Err(detail) => {
                        self.problem(choice.at, detail);
                        None
                    }
                }
            }
        };
        let Some((text, metadata)) = self.said(choice.at, said) else {
            return Ok(None);
        };
        if let Some(speaker) = &text.speaker {
            let detail = format!("Recite choices have no speaker, so `{speaker}` is left out.");
            self.loss(choice.at, detail);
        }
        if text.plural.is_some() {
            self.problem(
                choice.at,
                "Only a line can have a plural in Recite. Write a choice for \
                 each case, with a condition.",
            );
        }
        let placeholders = self.placeholders(choice.at, &text.variables, None);
        let (id, origin) = self.id(choice.at, said)?;
        if requires.is_some() && self.project.tool.family == SourceFamily::Ink {
            self.loss(
                choice.at,
                "Ink hides this choice when it is unavailable. Recite shows its text as a \
                 locked option. To hide it, use `:if` to show a prompt that omits this choice.",
            );
        }
        Ok(Some(ChoiceRecord {
            id: id.into(),
            text: text.text.into(),
            placeholders,
            metadata,
            requires,
            reason: None,
            echo: choice.echoes.then_some(Echo::SelectedText),
            target: None,
            origin,
        }))
    }

    fn said(&mut self, at: SourceLine<'s>, said: &Said<'s>) -> Option<(Text, Metadata<'static>)> {
        let mut metadata = Metadata::new();
        for hashtag in &said.hashtags {
            let schema = self.project.types;
            if !values::add_metadata(&mut metadata, &hashtag.key, &hashtag.value, schema) {
                let detail = format!(
                    "Recite can't use the tag `#{}`. Give it another name or a plain value.",
                    hashtag.written
                );
                self.loss(at, detail);
            }
        }
        match &said.text {
            Ok(text) => {
                for detail in &text.losses {
                    self.loss(at, detail.clone());
                }
                Some((text.clone(), metadata))
            }
            Err(detail) => {
                self.problem(at, detail.clone());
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
                            "The variable {} is now `{name}`, so your game has to supply \
                             `{name}`.",
                            self.project.tool.variable(variable)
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
        let provenance = provenance(source_id, &[at])?;
        let original = said.id.as_deref();
        if let Some(id) = original
            && !self.project.line_ids.insert(id.to_owned())
        {
            self.problem(
                at,
                format!(
                    "Another line has `#{}:{id}`. Give this one its own ID.",
                    self.project.tool.id_tag
                ),
            );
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
