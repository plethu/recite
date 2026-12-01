#![cfg(test)]

use std::path::Path;

use recite_compiler::authoring::{FixtureIdentity, Observation, RunFailure, RunOutcome};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    canonical_source_fingerprint,
};
use recite_core::{ChoiceId, LineId};
use recite_fixture::{FixtureError, RuntimeFixture, observe_coverage};

const SCENE: &str = concat!(
    ":: start default\n",
    ":if ready()\n",
    "  > @ask\n",
    "    Where to?\n",
    "    ? @dock\n",
    "      The dock.\n",
    "      -> END\n",
    "    ? @home\n",
    "      Home.\n",
    "      -> END\n",
    "-> END\n",
);

fn compile() -> CompiledDialogue {
    let report = compile_inputs(
        [CompileInput::new("scenes/dock.recite", SCENE)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("build/dock.recitec").expect("asset id"),
            SourceMapId::new("build/dock.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

fn run(source: &str) -> Result<RunOutcome, FixtureError> {
    run_with_limit(source, 100).map(|(outcome, _)| outcome)
}

fn run_with_limit(
    source: &str,
    limit: usize,
) -> Result<(RunOutcome, Vec<Observation>), FixtureError> {
    let dialogue = compile();
    let fixture = RuntimeFixture::parse(Path::new("fixtures/dock.toml"), source).expect("fixture");
    let identity = FixtureIdentity {
        path: "fixtures/dock.toml".to_owned(),
        fingerprint: canonical_source_fingerprint(source),
        locale: None,
        catalogues: Vec::new(),
    };
    let run = observe_coverage(&dialogue, "start", &fixture, identity, None, limit)?;
    Ok((run.outcome, run.observations))
}

#[test]
fn a_complete_fixture_records_what_the_run_reached() {
    let (outcome, observations) = run_with_limit(
        "[conditions]\n\"ready()\" = true\n[choices]\nask = \"home\"\n",
        100,
    )
    .expect("run");

    assert_eq!(outcome, RunOutcome::Completed);
    for expected in [
        Observation::Line(LineId::new("ask").expect("id")),
        Observation::Offered(ChoiceId::new("dock").expect("id")),
        Observation::Selected(ChoiceId::new("home").expect("id")),
    ] {
        assert!(observations.contains(&expected), "{observations:?}");
    }
    assert!(!observations.contains(&Observation::Selected(ChoiceId::new("dock").expect("id"))));
}

#[test]
fn a_missing_answer_ends_the_run_without_inventing_one() {
    assert_eq!(
        run("").expect("run"),
        RunOutcome::Failed(RunFailure::MissingCondition {
            query: "ready()".to_owned()
        })
    );
    assert_eq!(
        run("[conditions]\n\"ready()\" = true\n").expect("run"),
        RunOutcome::Failed(RunFailure::MissingChoice {
            prompt_keys: vec!["ask".to_owned(), "start".to_owned()]
        })
    );
    assert!(matches!(
        run("[conditions]\n\"ready()\" = true\n[choices]\nask = 3\n").expect("run"),
        RunOutcome::Failed(RunFailure::Error { message }) if message.contains("index 3 is out of range")
    ));
}

#[test]
fn the_step_limit_stops_a_run_and_marks_it() {
    let (outcome, _) =
        run_with_limit("[conditions]\n\"ready()\" = true\n[choices]\nask = 1\n", 1).expect("run");
    assert_eq!(outcome, RunOutcome::StoppedAtLimit { limit: 1 });
}

#[test]
fn a_scene_that_cannot_start_is_an_error() {
    let dialogue = compile();
    let fixture = RuntimeFixture::parse(Path::new("f.toml"), "").expect("fixture");
    let identity = FixtureIdentity {
        path: "f.toml".to_owned(),
        fingerprint: canonical_source_fingerprint(""),
        locale: None,
        catalogues: Vec::new(),
    };
    assert!(observe_coverage(&dialogue, "cellar", &fixture, identity, None, 10).is_err());
}
