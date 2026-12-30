#![cfg(test)]
//! Whether a story plays in Recite as it does in the tool it's from. `just engines ink` checks that
//! Ink itself plays what its transcripts say.
use std::cell::RefCell;
use std::collections::BTreeMap;

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::ScalarValue;
use recite_core::compiled::{CompiledDialogue, SchemaFingerprint};
use recite_import::{
    ImportFile, ImportReport, ImportRequest, SourceFamily, VariableAccess, VariableValue, import,
};
use recite_runtime::localisation::{InterpolationValueProvider, LocaleError};
use recite_runtime::{
    ChoiceEchoMode, ConditionArgument, ConditionEvaluationError, ConditionQuery, ConditionValue,
    DialogueArgument, DialogueContext, DialogueEffectRequest, DialogueEvent, EffectAck,
    LocaleResolution, acknowledge_effect, choose_with, next_with, start_scene,
};

fn check(family: SourceFamily, story: &str, transcript: &str) {
    let files = [ImportFile::new("story", "story.recite", story)];
    let mut request = ImportRequest::new(family, &files);
    request.writes_game_code = true;
    let report = import(&request).expect("import");
    let source = &report.files[0].source;
    let left = source.contains("TODO: ") && !source.contains("# TODO: a joke");
    assert!(!left, "{source}\n{:#?}", report.items);
    let picks = transcript
        .lines()
        .filter_map(|line| line.strip_prefix("> "));
    let picks = picks.map(|pick| pick.parse().expect("a number"));
    let played = play(&report, picks, transcript);
    assert_eq!(
        played,
        transcript.lines().collect::<Vec<_>>(),
        "{}\n\n{source}",
        played.join("\n")
    );
}

macro_rules! plays {
    ($family:ident, $folder:literal, $extension:literal: $($story:ident),+ $(,)?) => {$(
        #[test]
        fn $story() {
            check(
                SourceFamily::$family,
                include_str!(concat!("fixtures/", $folder, "/", stringify!($story), $extension)),
                include_str!(concat!("fixtures/", $folder, "/", stringify!($story), ".txt")),
            );
        }
    )+};
}

mod ink {
    use super::{SourceFamily, check};

    #[test]
    fn an_exhausted_prompt_takes_the_automatic_fallback() {
        check(
            SourceFamily::Ink,
            concat!(
                "VAR met = false\nVAR ready = false\n",
                "+ {met} [Ask] -> END\n+ {met && ready} [Continue] -> END\n+ -> END\n",
            ),
            "END",
        );
    }

    plays!(Ink, "ink", ".ink": braces, conditions, joined, labels, once, text, values, visibility, visits, weave);
}

mod twine {
    use super::{SourceFamily, check};

    plays!(Twee, "twee", ".twee": choices, harlowe, text);
}

/// A game that keeps a story's variables.
struct Game {
    variables: BTreeMap<String, RefCell<ScalarValue>>,
    functions: BTreeMap<String, (String, VariableAccess)>,
}

impl Game {
    fn new(report: &ImportReport) -> Self {
        let variables = report.variables.iter().map(|variable| {
            let value = match &variable.starting_value {
                VariableValue::Text(value) => ScalarValue::String(value.clone()),
                VariableValue::Integer(value) => ScalarValue::Integer(*value),
                VariableValue::Float(value) => ScalarValue::Float(value.parse().expect("a number")),
                VariableValue::Boolean(value) => ScalarValue::Boolean(*value),
            };
            (variable.name.clone(), RefCell::new(value))
        });
        let functions = report.variables.iter().flat_map(|variable| {
            let functions = variable.functions.iter();
            functions.map(|function| {
                (
                    function.name.clone(),
                    (variable.name.clone(), function.access),
                )
            })
        });
        Self {
            variables: variables.collect(),
            functions: functions.collect(),
        }
    }

    fn act(&self, effect: &DialogueEffectRequest) {
        let (variable, access) = &self.functions[&effect.function];
        let mut value = self.variables[variable].borrow_mut();
        let argument = match &effect.args[0] {
            DialogueArgument::String(value) => ScalarValue::String(value.clone()),
            DialogueArgument::Integer(value) => ScalarValue::Integer(*value),
            DialogueArgument::Float(value) => ScalarValue::Float(*value),
            DialogueArgument::Boolean(value) => ScalarValue::Boolean(*value),
            argument @ DialogueArgument::Identifier(_) => panic!("{argument:?}"),
        };
        *value = match (access, &*value, argument) {
            (VariableAccess::Set, _, argument) => argument,
            (VariableAccess::Change, ScalarValue::Integer(from), ScalarValue::Integer(by)) => {
                ScalarValue::Integer(from + by)
            }
            (VariableAccess::Change, ScalarValue::Float(from), ScalarValue::Float(by)) => {
                ScalarValue::Float(from + by)
            }
            change => panic!("{change:?}"),
        };
    }
}

impl DialogueContext for Game {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        let (variable, access) = &self.functions[query.function()];
        let value = self.variables[variable].borrow();
        let number = |value: &ScalarValue| match value {
            ScalarValue::Integer(value) => i32::try_from(*value).expect("small number").into(),
            ScalarValue::Float(value) => *value,
            value => panic!("{value:?}"),
        };
        let argument = query
            .arguments()
            .iter()
            .next()
            .map(|argument| match argument {
                ConditionArgument::String(value) => ScalarValue::String(value.to_owned()),
                ConditionArgument::Integer(value) => ScalarValue::Integer(value),
                ConditionArgument::Float(value) => ScalarValue::Float(value),
                argument => panic!("{argument:?}"),
            });
        let is_met = match (access, &argument) {
            (VariableAccess::IsTrue, None) => *value == ScalarValue::Boolean(true),
            (VariableAccess::Is, Some(argument)) => *value == *argument,
            (VariableAccess::Over, Some(argument)) => number(&value) > number(argument),
            (VariableAccess::AtLeast, Some(argument)) => number(&value) >= number(argument),
            (VariableAccess::Under, Some(argument)) => number(&value) < number(argument),
            (VariableAccess::AtMost, Some(argument)) => number(&value) <= number(argument),
            question => panic!("{question:?}"),
        };
        Ok(ConditionValue::Bool(is_met))
    }
}

impl InterpolationValueProvider for Game {
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        Ok(self.variables.get(name).map(|value| value.borrow().clone()))
    }
}

/// Plays `report` with the choices numbered `picks`, and writes down what a player sees. Some
/// lines go together in Ink and Twine that Recite keeps apart, so all the text between two choices goes on one line.
fn play(
    report: &ImportReport,
    mut picks: impl Iterator<Item = usize>,
    transcript: &str,
) -> Vec<String> {
    let show_locked = report.family == SourceFamily::Ink;
    let show_effects = transcript.lines().any(|line| line.starts_with("EFFECT "));
    let asset = compiled(report);
    let game = Game::new(report);
    let values = || LocaleResolution::new().with_values(&game);
    let mut session = start_scene(&asset, None).expect("start");
    let mut seen = Vec::new();
    let mut said = Vec::new();
    let mut event = next_with(&asset, &mut session, &game, values()).expect("next");
    loop {
        match event {
            DialogueEvent::Line(line) => said.push(line.text.replace('\n', " ")),
            DialogueEvent::Effect(effect) => {
                if show_effects {
                    seen.push(format!("EFFECT {}", effect.function));
                }
                game.act(&effect);
                acknowledge_effect(&mut session, effect.id, EffectAck::Completed)
                    .expect("acknowledge");
            }
            DialogueEvent::End { .. } => {
                seen.extend((!said.is_empty()).then(|| said.join(" ")));
                seen.push("END".to_owned());
                return seen;
            }
            DialogueEvent::Prompt { line, choices } => {
                said.extend(line.map(|line| line.text.replace('\n', " ")));
                seen.extend((!said.is_empty()).then(|| said.join(" ")));
                said.clear();
                seen.extend(choices.iter().filter_map(|choice| {
                    if choice.availability.is_available() {
                        Some(format!("? {}", choice.text))
                    } else {
                        show_locked.then(|| format!("LOCKED {}", choice.text))
                    }
                }));
                let offered = choices
                    .iter()
                    .filter(|choice| choice.availability.is_available());
                let offered = offered.collect::<Vec<_>>();
                let Some(pick) = picks.next() else {
                    return seen;
                };
                seen.push(format!("> {pick}"));
                let choice = offered[pick - 1];
                if choice.echo == ChoiceEchoMode::SelectedText {
                    if show_effects {
                        seen.push(format!("ECHO {}", choice.text));
                    }
                    said.push(choice.text.clone());
                }
                event = choose_with(&asset, &mut session, choice.id.clone(), &game, values())
                    .expect("choose");
                continue;
            }
        }
        event = next_with(&asset, &mut session, &game, values()).expect("next");
    }
}

fn compiled(report: &ImportReport) -> CompiledDialogue {
    let options = CompileOptions::for_asset("story", SchemaFingerprint::NoSchema).expect("options");
    let source = &report.files[0].source;
    let compiled = compile_inputs([CompileInput::new("story.recite", source)], options);
    let compiled = compiled.expect("compile");
    let asset = compiled
        .asset
        .unwrap_or_else(|| panic!("{source}\n{:#?}", compiled.diagnostics));
    asset.dialogue
}
