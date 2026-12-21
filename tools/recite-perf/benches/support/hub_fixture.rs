//! A fixture run through a hub that returns to its own menu, one listed value per visit.
use std::fmt::Write as _;
use std::path::Path;

use recite_compiler::authoring::{FixtureIdentity, FixtureRun, Observation, RunOutcome};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    canonical_source_fingerprint,
};
use recite_fixture::{RuntimeFixture, observe_coverage};

const HUB: &str = concat!(
    ":: hub default\n",
    ":if greeted()\n",
    "  > @again\n",
    "    Back so soon?\n",
    ":else\n",
    "  > @hello\n",
    "    Captain's office.\n",
    "> @menu\n",
    "  What do you need?\n",
    "  ? @ask_mill\n",
    "    About the mill.\n",
    "    -> hub\n",
    "  ? @ask_orla\n",
    "    About Orla.\n",
    "    -> hub\n",
    "  ? @leave\n",
    "    Nothing.\n",
    "    -> END\n",
);

pub(super) struct Input {
    dialogue: CompiledDialogue,
    fixture: RuntimeFixture,
    identity: FixtureIdentity,
    visits: usize,
}

pub(super) struct Ran {
    run: FixtureRun,
    visits: usize,
}

/// The hub compiled, and a fixture whose choices take the mill and Orla in turn for `visits - 1`
/// visits, then leave.
pub(super) fn prepare(visits: usize) -> Input {
    let report = compile_inputs(
        [CompileInput::new("scenes/hub.recite", HUB)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").unwrap_or_else(|error| panic!("version: {error}")),
            CompiledAssetId::new("build/hub.recitec").unwrap_or_else(|error| panic!("id: {error}")),
            SourceMapId::new("build/hub.recitec.map")
                .unwrap_or_else(|error| panic!("map: {error}")),
            SchemaFingerprint::NoSchema,
        ),
    )
    .unwrap_or_else(|error| panic!("compile: {error}"));
    let dialogue = report
        .asset
        .unwrap_or_else(|| panic!("asset: {:?}", report.diagnostics))
        .dialogue;
    let mut greeted = String::from("false");
    let mut topics = String::new();
    for visit in 1..visits {
        greeted.push_str(", true");
        let topic = if visit % 2 == 0 {
            "ask_orla"
        } else {
            "ask_mill"
        };
        let _ = write!(topics, "\"{topic}\", ");
    }
    let source = format!(
        "[dialogue]\nchoices = [{topics}\"leave\"]\n\n[conditions]\n\"greeted()\" = [{greeted}]\n"
    );
    let fixture = RuntimeFixture::parse(Path::new("fixtures/hub.toml"), &source)
        .unwrap_or_else(|error| panic!("fixture: {error}"));
    let identity = FixtureIdentity {
        path: "fixtures/hub.toml".to_owned(),
        fingerprint: canonical_source_fingerprint(&source),
        locale: None,
        catalogues: Vec::new(),
    };
    Input {
        dialogue,
        fixture,
        identity,
        visits,
    }
}

pub(super) fn run(input: Input) -> Ran {
    let Input {
        dialogue,
        fixture,
        identity,
        visits,
    } = input;
    let run = observe_coverage(&dialogue, "hub", &fixture, identity, None, visits * 10)
        .unwrap_or_else(|error| panic!("run: {error}"));
    Ran { run, visits }
}

pub(super) fn validate(ran: Ran) {
    let Ran { run, visits } = ran;
    assert_eq!(run.outcome, RunOutcome::Completed);
    let selected = run
        .observations
        .iter()
        .filter(|observation| matches!(observation, Observation::Selected(_)))
        .count();
    assert_eq!(selected, visits);
}
