#![cfg(test)]

use std::collections::BTreeSet;
use std::path::Path;

use proptest::collection::vec;
use proptest::prelude::*;
use recite_compiler::authoring::{
    CoverageState, DialoguePaths, FixtureIdentity, FixtureRun, Observation, RunOutcome,
    coverage_report,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    canonical_source_fingerprint,
};
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};
use recite_core::{BlockId, ScalarValue};
use recite_fixture::{RuntimeFixture, observe_coverage, open_session, starter_fixtures};
use recite_runtime::localisation::InterpolationValues;
use recite_runtime::preview::{
    PreviewConditionRequest, PreviewConditionResult, PreviewEvent, PreviewInputRevision,
    PreviewInputs,
};
use recite_runtime::{ConditionArgument, ConditionValue, EffectAck, EffectMode, TraversalStep};
use recite_testkit::{
    ASSET_ID, HostState, HostValue, Program, SCHEMA_JSON, SCHEMA_PATH, host_states, program,
};

const MAX_STEPS: usize = 64;

fn schema() -> ProjectSchema {
    load_schema_manifest_str(SCHEMA_PATH, SCHEMA_JSON)
        .schema
        .expect("generated schema is valid")
}

fn compile(program: &Program, schema: &ProjectSchema) -> CompiledDialogue {
    let sources = program.sources();
    CompileRequest::new(
        sources
            .iter()
            .map(|(path, source)| CompileInput::new(path.as_str(), source.as_str())),
        CompileOptions::new(
            CompilerVersion::new("0.0.1").expect("version"),
            CompiledAssetId::new(ASSET_ID).expect("asset id"),
            SourceMapId::new("generated.recitec.map").expect("map id"),
            schema.canonical_fingerprint(),
        ),
        Some(schema),
    )
    .asset()
    .expect("generated program compiles")
    .asset
    .expect("generated program is valid")
    .dialogue
}

fn value(host: &HostState, request: &PreviewConditionRequest) -> PreviewConditionResult {
    let arguments = request
        .query()
        .arguments()
        .iter()
        .map(|argument| match ConditionArgument::from(argument) {
            ConditionArgument::Identifier(name) => name,
            other => panic!("generated conditions take identifiers, not {other:?}"),
        })
        .collect::<Vec<_>>();
    let value = host
        .value(request.query().function(), &arguments)
        .expect("the schema declares every generated condition");
    PreviewConditionResult::Value(match value {
        HostValue::Bool(value) => ConditionValue::Bool(value),
        HostValue::Variant(variant) => ConditionValue::EnumVariant(variant.to_owned()),
    })
}

fn identity() -> FixtureIdentity {
    FixtureIdentity {
        path: "generated".to_owned(),
        fingerprint: canonical_source_fingerprint(""),
        locale: None,
        catalogues: Vec::new(),
    }
}

/// Plays the scene with a game whose state is one of `hosts` until the next event, then another.
fn observe(asset: &CompiledDialogue, entry: &BlockId, hosts: &[HostState]) -> FixtureRun {
    let mut values = InterpolationValues::new();
    values.insert("count".to_owned(), ScalarValue::Integer(1));
    let inputs = PreviewInputs::new()
        .with_interpolation_values(&values)
        .with_revision(PreviewInputRevision::new(0));
    let mut session = open_session(asset, entry.as_str(), None).expect("scene opens");
    let mut observations = Vec::new();
    let mut hosts = hosts.iter().cycle();
    let mut host = hosts.next().expect("a host");
    let mut output = session.step(inputs);
    let mut steps = 1;
    'play: while steps < MAX_STEPS {
        steps += 1;
        let mut next = None;
        for event in output.events() {
            match event {
                PreviewEvent::End { .. } | PreviewEvent::Error(_) => break 'play,
                PreviewEvent::ConditionRequested(request) => {
                    next = Some(session.resolve(request.id(), value(host, request), inputs));
                }
                PreviewEvent::Line(line) => {
                    observations.push(Observation::Line(line.id.clone()));
                    host = hosts.next().expect("hosts repeat");
                }
                PreviewEvent::Prompt(prompt) => {
                    observations
                        .extend(prompt.line().map(|line| Observation::Line(line.id.clone())));
                    let available = prompt
                        .choices()
                        .iter()
                        .filter(|choice| choice.availability.is_available())
                        .map(|choice| choice.id.as_str())
                        .collect::<Vec<_>>();
                    let Some(picked) = host.pick(&available) else {
                        break 'play;
                    };
                    let picked = prompt
                        .choices()
                        .iter()
                        .find(|choice| choice.id.as_str() == picked)
                        .expect("the picked choice is offered")
                        .id
                        .clone();
                    observations.push(Observation::Selected(picked.clone()));
                    host = hosts.next().expect("hosts repeat");
                    next = Some(session.choose(picked, inputs));
                }
                PreviewEvent::EffectRequested(effect) => {
                    host = hosts.next().expect("hosts repeat");
                    if effect.mode == EffectMode::Blocking {
                        next = Some(session.acknowledge(effect.id.clone(), EffectAck::Completed));
                    }
                }
                _ => {}
            }
        }
        output = next.unwrap_or_else(|| session.step(inputs));
    }
    observations.extend(session.trace().path().iter().filter_map(|step| match step {
        TraversalStep::EnteredBlock(block) => Some(Observation::EnteredBlock(*block)),
        TraversalStep::TookBranch { statement, arm } => Some(Observation::TookBranch {
            statement: *statement,
            arm: *arm,
        }),
        _ => None,
    }));
    FixtureRun {
        fixture: identity(),
        observations,
        outcome: RunOutcome::Completed,
        steps,
    }
}

/// Without a schema, one query can be asked for as true or false and as a variant.
#[test]
fn a_condition_asked_for_in_two_ways_is_answered_in_both() {
    let source = concat!(
        ":: start default\n",
        ":if mood()\n",
        "  > @good\n",
        "    Good.\n",
        ":match mood()\n",
        "  :case low\n",
        "    > @low\n",
        "      Low.\n",
        "  :case _\n",
        "    > @other\n",
        "      Other.\n",
    );
    let asset = CompileRequest::new(
        [CompileInput::new("mood.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.0.1").expect("version"),
            CompiledAssetId::new(ASSET_ID).expect("asset id"),
            SourceMapId::new("mood.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
        None,
    )
    .asset()
    .expect("compiles")
    .asset
    .expect("valid")
    .dialogue;
    let entry = asset.blocks[0].id.clone();
    let whole = DialoguePaths::new(&asset, None);
    let paths = whole.scene(&entry).expect("paths");
    let report = coverage_report(&asset, &entry, &[]).expect("report");
    let runs = starter_fixtures(&asset, &entry, None, &paths, &report)
        .expect("starters")
        .iter()
        .map(|starter| {
            let text = &starter.text;
            let fixture = RuntimeFixture::parse(Path::new("starter.toml"), text).expect("parses");
            observe_coverage(
                &asset,
                entry.as_str(),
                &fixture,
                identity(),
                None,
                usize::MAX,
            )
            .expect("scene starts")
        })
        .collect::<Vec<_>>();
    let after = coverage_report(&asset, &entry, &runs).expect("report");
    assert!(
        after
            .items()
            .iter()
            .all(|item| item.state == CoverageState::Visited),
        "{runs:?}"
    );
}

proptest! {
    #[test]
    fn nothing_proved_out_of_reach_is_ever_reached(
        program in program(),
        hosts in vec(host_states(), 1..12),
    ) {
        let schema = schema();
        let asset = compile(&program, &schema);
        let entry = asset.blocks[asset.default_block.as_u32() as usize].id.clone();
        let whole = DialoguePaths::new(&asset, Some(&schema));
        let paths = whole.scene(&entry).expect("paths");
        let run = observe(&asset, &entry, &hosts);
        let report = coverage_report(&asset, &entry, &[run]).expect("report");
        for item in report.items().iter().filter(|item| item.state == CoverageState::Visited) {
            prop_assert!(paths.reaches(&item.unit), "{:?} was reached", item.unit);
        }
    }

    #[test]
    fn starter_fixtures_reach_everything_not_proved_out_of_reach(program in program()) {
        let schema = schema();
        let asset = compile(&program, &schema);
        let entry = asset.blocks[asset.default_block.as_u32() as usize].id.clone();
        let whole = DialoguePaths::new(&asset, Some(&schema));
        let paths = whole.scene(&entry).expect("paths");
        let report = coverage_report(&asset, &entry, &[]).expect("report");
        let starters = starter_fixtures(&asset, &entry, None, &paths, &report)
            .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
        let mut reached = BTreeSet::new();
        for starter in &starters {
            let text = &starter.text;
            let fixture = RuntimeFixture::parse(Path::new("starter.toml"), text)
                .expect("starter parses");
            let run = observe_coverage(&asset, entry.as_str(), &fixture, identity(), None, usize::MAX)
                .expect("scene starts");
            prop_assert_eq!(&run.outcome, &RunOutcome::Completed, "{}", text);
            let after = coverage_report(&asset, &entry, &[run]).expect("report");
            let visited = after
                .items()
                .iter()
                .filter(|item| item.state == CoverageState::Visited)
                .map(|item| item.unit.clone())
                .collect::<BTreeSet<_>>();
            for unit in &starter.reaches {
                prop_assert!(visited.contains(unit), "{:?} from {}", unit, text);
                prop_assert!(reached.insert(unit.clone()), "{:?} twice", unit);
            }
        }
        let can_end = !paths
            .findings(&report)
            .iter()
            .any(|finding| finding.diagnostic.code.as_str() == "RECITE_PROJECT015");
        // A fixture can't ask for a waiting prompt to be checked again, which can free a choice its
        // own branch rules out.
        let choices_stay_open = asset
            .choices
            .iter()
            .all(|choice| choice.availability_requirement.is_none());
        if can_end && choices_stay_open {
            for item in report.items() {
                prop_assert_eq!(
                    paths.reaches(&item.unit),
                    reached.contains(&item.unit),
                    "{:?}",
                    &item.unit
                );
            }
        }
    }
}
