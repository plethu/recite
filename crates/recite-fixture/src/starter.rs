//! Fixtures written for the parts of a scene that no fixture reaches yet.

use std::cell::RefCell;
use std::collections::BTreeMap;

use recite_compiler::authoring::{
    CoverageReport, CoverageState, CoverageUnit, PlayAnswer, PlayLeg, ScenePaths, ScenePlay,
};
use recite_core::ast::InterpolationType;
use recite_core::compiled::CompiledDialogue;
use recite_core::{BlockId, ScalarValue};
use recite_runtime::localisation::{InterpolationValueProvider, LocaleError};
use recite_runtime::preview::{
    PreviewConditionRequest, PreviewConditionResult, PreviewEvent, PreviewInputRevision,
    PreviewInputs,
};
use recite_runtime::{
    ConditionArgument, ConditionExpectedType, ConditionValue, EffectAck, EffectMode,
};

use crate::document::FixtureDocument;
use crate::drive::open_session;
use crate::error::FixtureError;
use crate::query::{condition_query, format_condition_query};
use crate::take::Take;

/// A fixture that plays the scene to its end by way of something no fixture reached.
#[derive(Debug)]
pub struct StarterFixture {
    /// Everything it reaches that nothing before it did, in play order.
    pub reaches: Vec<CoverageUnit>,
    pub document: FixtureDocument,
}

impl StarterFixture {
    /// What to call it after: the last thing only it reaches, by its stable ID if anything has one.
    #[must_use]
    pub fn target(&self) -> Option<&CoverageUnit> {
        self.reaches
            .iter()
            .rfind(|unit| !matches!(unit, CoverageUnit::Arm(_)))
            .or(self.reaches.last())
    }
}

/// Fixtures that between them reach everything `report` misses and a fixture can reach.
pub fn starter_fixtures(
    asset: &CompiledDialogue,
    entry: &BlockId,
    scene: Option<&str>,
    paths: &ScenePaths<'_>,
    report: &CoverageReport,
) -> Result<Vec<StarterFixture>, FixtureError> {
    let missing = report
        .items()
        .iter()
        .filter(|item| item.state != CoverageState::Visited)
        .map(|item| &item.unit);
    paths
        .plays(missing)
        .into_iter()
        .map(|play| {
            Ok(StarterFixture {
                document: record(asset, entry, scene, &play)?,
                reaches: play.reaches,
            })
        })
        .collect()
}

/// Plays the scene as `play` says and writes down what it answered.
fn record(
    asset: &CompiledDialogue,
    entry: &BlockId,
    scene: Option<&str>,
    play: &ScenePlay<'_>,
) -> Result<FixtureDocument, FixtureError> {
    let values = Placeholders::new(asset);
    let inputs = PreviewInputs::new()
        .with_interpolation_values(&values)
        .with_revision(PreviewInputRevision::new(0));
    let mut session = open_session(asset, entry.as_str(), None)?;
    let mut events = Vec::new();
    let mut legs = play.legs.iter();
    let mut leg = legs.next();
    let mut output = session.step(inputs);
    'play: loop {
        let mut next = None;
        for event in output.events() {
            events.push(event.clone());
            match event {
                PreviewEvent::Error(error) => return Err(FixtureError::Preview(error.clone())),
                PreviewEvent::End { .. } => break 'play,
                PreviewEvent::ConditionRequested(request) => {
                    next = Some(session.resolve(request.id(), answer(leg, request), inputs));
                }
                PreviewEvent::Prompt(_) => {
                    let choice = leg.and_then(|leg| leg.choice.clone()).ok_or_else(|| {
                        FixtureError::MalformedAsset {
                            reason: "the scene strayed from the play worked out for it".to_owned(),
                        }
                    })?;
                    leg = legs.next();
                    next = Some(session.choose(choice, inputs));
                }
                PreviewEvent::Line(_) => leg = legs.next(),
                PreviewEvent::EffectRequested(effect) => {
                    leg = legs.next();
                    if effect.mode == EffectMode::Blocking {
                        next = Some(session.acknowledge(effect.id.clone(), EffectAck::Completed));
                    }
                }
                _ => {}
            }
        }
        output = next.unwrap_or_else(|| session.step(inputs));
    }
    let mut document = FixtureDocument::default();
    if let Some(scene) = scene {
        document.name_scene(scene);
    }
    document.record(&Take::of_run(&events).settled());
    for (name, value) in values.used.into_inner() {
        document.give_value(&name, &value);
    }
    Ok(document)
}

/// What the play needs the condition to be, or false when it goes the same way whatever
/// it is.
fn answer(leg: Option<&PlayLeg<'_>>, request: &PreviewConditionRequest) -> PreviewConditionResult {
    let query = condition_query(request);
    let expected = request.query().expected_type();
    let needed = leg
        .into_iter()
        .flat_map(|leg| &leg.answers)
        .find(|(call, answer)| {
            let kind = match answer {
                PlayAnswer::Bool(_) => ConditionExpectedType::Bool,
                PlayAnswer::Variant(_) => ConditionExpectedType::Enum,
            };
            kind == expected
                && format_condition_query(
                    &call.function,
                    call.args.iter().map(ConditionArgument::from),
                ) == query
        });
    PreviewConditionResult::Value(match needed {
        Some((_, PlayAnswer::Bool(value))) => ConditionValue::Bool(*value),
        Some((_, PlayAnswer::Variant(variant))) => ConditionValue::EnumVariant(variant.clone()),
        None => ConditionValue::Bool(false),
    })
}

/// Stands in for each interpolated value the game would give, and remembers which it was asked for.
struct Placeholders<'a> {
    types: BTreeMap<&'a str, InterpolationType>,
    used: RefCell<BTreeMap<String, ScalarValue>>,
}

impl<'a> Placeholders<'a> {
    fn new(asset: &'a CompiledDialogue) -> Self {
        let lines = asset.lines.iter().map(|line| &line.interpolation_bindings);
        let choices = asset
            .choices
            .iter()
            .map(|choice| &choice.interpolation_bindings);
        Self {
            types: lines
                .chain(choices)
                .flatten()
                .map(|binding| (binding.value.as_str(), binding.value_type))
                .collect(),
            used: RefCell::default(),
        }
    }
}

impl InterpolationValueProvider for Placeholders<'_> {
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        let value = self.types.get(name).map(|kind| match kind {
            InterpolationType::String => ScalarValue::String(name.to_owned()),
            InterpolationType::Integer => ScalarValue::Integer(1),
            InterpolationType::Float => ScalarValue::Float(1.0),
            InterpolationType::Boolean => ScalarValue::Boolean(true),
        });
        if let Some(value) = &value {
            self.used
                .borrow_mut()
                .insert(name.to_owned(), value.clone());
        }
        Ok(value)
    }
}
