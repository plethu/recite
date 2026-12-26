//! A schema for a project that came without one, from what its dialogue uses.
mod value;

use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::{EffectMode, InterpolationType};
use recite_core::markup::{MarkupValidationIssue, validate_markup};
use recite_core::schema::{
    ConditionDefinition, ConditionReturnType, EffectDefinition, EnumTypeDefinition,
    InputDefinition, MarkupDefinition, MetadataDefinition, MetadataTarget, ParameterDefinition,
    ProjectSchema, SchemaTypeDefinition, SpeakerDefinition,
};

use crate::dialogue::File;
use crate::dialogue::values::{Arg, Call, MetadataValue};
use crate::dialogue::visit::{Part, visit};
use value::Kind;

/// What the dialogue can't say for itself.
pub(crate) struct Known<'a> {
    /// The name players see for each speaker whose ID is different.
    pub(crate) display_names: &'a BTreeMap<String, String>,
    /// The parameter of each effect that adds to a variable.
    pub(crate) amounts: &'a BTreeSet<&'a str>,
}

/// Something the dialogue uses in ways that no schema allows.
pub(crate) struct Conflict {
    pub(crate) name: String,
    pub(crate) reason: String,
}

impl Conflict {
    fn new(name: &str, reason: String) -> Self {
        Self {
            name: name.to_owned(),
            reason,
        }
    }
}

/// The schema for `files`.
pub(crate) fn schema(files: &[File<'_>], known: &Known<'_>) -> Result<ProjectSchema, Conflict> {
    let mut uses = Uses::default();
    let mut conflict = None;
    visit(files, &mut |part| {
        if conflict.is_none() {
            conflict = uses.add(part).err();
        }
    });
    conflict.map_or_else(|| Ok(uses.schema(known)), Err)
}

/// The types of a function's arguments.
#[derive(Default)]
struct Params(Vec<Kind>);

impl Params {
    fn of(args: &[Arg<'_>]) -> Self {
        Self(args.iter().map(|arg| Kind::of(&arg.value)).collect())
    }

    fn join(&mut self, other: &Self, function: &str) -> Result<(), Conflict> {
        if self.0.len() != other.0.len() {
            let reason = format!(
                "`{function}` is used with {} and with {} arguments.",
                self.0.len(),
                other.0.len()
            );
            return Err(Conflict::new(function, reason));
        }
        for (kind, other) in self.0.iter_mut().zip(&other.0) {
            *kind = kind.join(*other);
        }
        Ok(())
    }

    fn definitions(&self, only: &str) -> Vec<ParameterDefinition> {
        let name = |index: usize| match self.0.len() {
            1 => only.to_owned(),
            _ => format!("value_{}", index + 1),
        };
        self.0
            .iter()
            .enumerate()
            .map(|(index, kind)| ParameterDefinition::new(name(index), kind.type_ref()))
            .collect()
    }
}

struct Asked {
    params: Params,
    /// What it can answer, when that isn't yes or no.
    answers: Option<BTreeSet<String>>,
}

struct Field {
    kind: Kind,
    targets: BTreeSet<MetadataTarget>,
    is_repeated: bool,
}

#[derive(Default)]
struct Uses {
    conditions: BTreeMap<String, Asked>,
    effects: BTreeMap<String, Params>,
    metadata: BTreeMap<String, Field>,
    speakers: BTreeSet<String>,
    inputs: BTreeMap<String, InterpolationType>,
    /// Each markup tag, and whether it has text inside it.
    tags: BTreeMap<String, bool>,
}

impl Uses {
    fn add(&mut self, part: Part<'_, '_>) -> Result<(), Conflict> {
        match part {
            Part::Condition(call) => self.condition(call, None),
            Part::Match(call, answers) => self.condition(call, Some(&answers)),
            Part::Effect(call) => {
                let params = Params::of(&call.args);
                match self.effects.get_mut(call.function.as_ref()) {
                    Some(known) => known.join(&params, &call.function),
                    None => {
                        self.effects.insert(call.function.to_string(), params);
                        Ok(())
                    }
                }
            }
            Part::Metadata(target, metadata) => {
                let mut seen = BTreeSet::new();
                for entry in metadata {
                    let MetadataValue::Scalar(value) = &entry.value else {
                        continue;
                    };
                    let kind = Kind::of(value);
                    let field = self
                        .metadata
                        .entry(entry.key.to_string())
                        .or_insert_with(|| Field {
                            kind,
                            targets: BTreeSet::new(),
                            is_repeated: false,
                        });
                    field.kind = field.kind.join(kind);
                    field.targets.insert(target);
                    field.is_repeated |= !seen.insert(entry.key.to_string());
                }
                Ok(())
            }
            Part::Speaker(speaker) => {
                self.speakers.insert(speaker.to_owned());
                Ok(())
            }
            Part::Text(text) => self.text(text),
            Part::Todo(_) => Ok(()),
            Part::Placeholder(placeholder) => {
                let value_type = placeholder
                    .value_type
                    .as_deref()
                    .and_then(InterpolationType::from_spelling)
                    .unwrap_or(InterpolationType::String);
                self.input(&placeholder.input, value_type)
            }
            Part::Count(input) => self.input(input, InterpolationType::Integer),
        }
    }

    fn condition(&mut self, call: &Call<'_>, answers: Option<&[&str]>) -> Result<(), Conflict> {
        let params = Params::of(&call.args);
        let answers = answers.map(|answers| answers.iter().map(|&answer| answer.to_owned()));
        let Some(known) = self.conditions.get_mut(call.function.as_ref()) else {
            let asked = Asked {
                params,
                answers: answers.map(Iterator::collect),
            };
            self.conditions.insert(call.function.to_string(), asked);
            return Ok(());
        };
        match (&mut known.answers, answers) {
            (Some(known), Some(answers)) => known.extend(answers),
            (None, None) => {}
            _ => {
                let reason = format!(
                    "`{}` answers yes or no in one place and with text in another.",
                    call.function
                );
                return Err(Conflict::new(&call.function, reason));
            }
        }
        known.params.join(&params, &call.function)
    }

    fn input(&mut self, input: &str, value_type: InterpolationType) -> Result<(), Conflict> {
        let known = *self.inputs.entry(input.to_owned()).or_insert(value_type);
        if known == value_type {
            return Ok(());
        }
        let reason = format!("`{input}` has more than one type.");
        Err(Conflict::new(input, reason))
    }

    fn text(&mut self, text: &str) -> Result<(), Conflict> {
        if !text.contains('[') {
            return Ok(());
        }
        let mut closed = BTreeSet::new();
        let mut opened = BTreeSet::new();
        for issue in validate_markup(text, &ProjectSchema::empty_v1()) {
            if let MarkupValidationIssue::UnknownTag { tag, span } = issue {
                let is_close = text[..span.start].ends_with('/');
                if is_close { &mut closed } else { &mut opened }.insert(tag);
            }
        }
        for tag in opened {
            let has_text = closed.contains(&tag);
            if *self.tags.entry(tag.clone()).or_insert(has_text) != has_text {
                let reason =
                    format!("`[{tag}]` has text inside it in one place and not in another.");
                return Err(Conflict::new(&tag, reason));
            }
        }
        Ok(())
    }

    fn schema(self, known: &Known<'_>) -> ProjectSchema {
        let mut schema = ProjectSchema::empty_v1();
        for speaker in self.speakers {
            let definition = known
                .display_names
                .get(&speaker)
                .map_or_else(SpeakerDefinition::default, SpeakerDefinition::named);
            schema.speakers.insert(speaker, definition);
        }
        for (name, asked) in self.conditions {
            let mut definition = ConditionDefinition::default();
            definition.params = asked.params.definitions("value");
            if let Some(answers) = asked.answers {
                let answers = SchemaTypeDefinition::Enum(EnumTypeDefinition::new(answers));
                schema.types.insert(name.clone(), answers);
                definition.returns = ConditionReturnType::Enum(name.clone());
            }
            schema.conditions.insert(name, definition);
        }
        for (name, params) in self.effects {
            let mut definition = EffectDefinition::new([EffectMode::Blocking].into());
            let is_amount = known.amounts.contains(name.as_str());
            definition.params = params.definitions(if is_amount { "amount" } else { "value" });
            schema.effects.insert(name, definition);
        }
        for (name, field) in self.metadata {
            let mut definition = MetadataDefinition::new(field.targets, field.kind.type_ref());
            definition.repeatable = field.is_repeated;
            schema.metadata.insert(name, definition);
        }
        schema.inputs = self
            .inputs
            .into_iter()
            .map(|(name, value_type)| (name, InputDefinition::new(value_type)))
            .collect();
        schema.markup = self
            .tags
            .into_iter()
            .map(|(name, has_text)| (name, MarkupDefinition::new(has_text, has_text)))
            .collect();
        schema
    }
}
