#![cfg(test)]

use recite_compiler::authoring::{
    ArmKey, CoverageItem, CoverageKind, CoverageReport, CoverageState, CoverageUnit,
    FixtureIdentity, FixtureRun, Observation, RunFailure, RunOutcome, UnmetReason, coverage_report,
    reached,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    BlockIndex, BranchArm, CompiledAssetId, CompiledDialogue, CompiledStatementKind,
    CompilerVersion, SchemaFingerprint, SourceMapId, StatementIndex, canonical_source_fingerprint,
};
use recite_core::{BlockId, ChoiceId, LineId};

const SCENE: &str = concat!(
    ":: start default\n",
    "> @ask\n",
    "  Where to?\n",
    "  ? @dock\n",
    "    The dock.\n",
    "    -> dock\n",
    "  ? @home\n",
    "    Home.\n",
    "    -> END\n",
    ":: dock\n",
    ":if ready()\n",
    "  > @clerk\n",
    "    Tickets, please.\n",
    ":match weather()\n",
    "  :case fog\n",
    "    > @fog\n",
    "      Fog on the river.\n",
    "  :case _\n",
    "    > @clear\n",
    "      Clear skies.\n",
    "-> start\n",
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

fn fixture(path: &str, source: &str) -> FixtureIdentity {
    FixtureIdentity {
        path: path.to_owned(),
        fingerprint: canonical_source_fingerprint(source),
        locale: None,
        catalogues: Vec::new(),
    }
}

fn statement(dialogue: &CompiledDialogue, matches: fn(&CompiledStatementKind) -> bool) -> usize {
    dialogue
        .statements
        .iter()
        .position(|statement| matches(&statement.kind))
        .expect("statement")
}

fn branch(statement: usize, arm: BranchArm) -> Observation {
    Observation::TookBranch {
        statement: StatementIndex::new(u32::try_from(statement).expect("index")),
        arm,
    }
}

/// Offers both choices, takes the dock, finds `ready()` false and fog on the river.
fn dock_run(dialogue: &CompiledDialogue, outcome: RunOutcome) -> FixtureRun {
    let if_statement = statement(dialogue, |kind| {
        matches!(kind, CompiledStatementKind::If { .. })
    });
    let match_statement = statement(dialogue, |kind| {
        matches!(kind, CompiledStatementKind::Match { .. })
    });
    let CompiledStatementKind::Match { arms, .. } = &dialogue.statements[match_statement].kind
    else {
        panic!("match");
    };
    FixtureRun {
        fixture: fixture("fixtures/dock.toml", "dock"),
        observations: vec![
            Observation::Line(LineId::new("ask").expect("id")),
            Observation::Offered(ChoiceId::new("dock").expect("id")),
            Observation::Offered(ChoiceId::new("home").expect("id")),
            Observation::Selected(ChoiceId::new("dock").expect("id")),
            Observation::EnteredBlock(BlockIndex::new(1)),
            branch(if_statement, BranchArm::Else),
            branch(match_statement, BranchArm::Match(arms.start)),
            Observation::Line(LineId::new("fog").expect("id")),
        ],
        outcome,
        steps: 6,
    }
}

fn item<'a>(report: &'a CoverageReport, key: &str) -> &'a CoverageItem {
    report
        .items()
        .iter()
        .find(|item| item.unit.key() == key)
        .expect("item")
}

fn start() -> BlockId {
    BlockId::new("start").expect("block")
}

#[test]
fn inventory_lists_every_unit_with_location_keyed_arms() {
    let dialogue = compile();
    let report = coverage_report(&dialogue, &start(), &[]).expect("report");

    let units = report
        .items()
        .iter()
        .map(|item| (item.unit.kind(), item.unit.key(), item.block.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        units,
        [
            (CoverageKind::Block, "start", "start"),
            (CoverageKind::Block, "dock", "dock"),
            (CoverageKind::Line, "ask", "start"),
            (CoverageKind::Choice, "dock", "start"),
            (CoverageKind::Choice, "home", "start"),
            (CoverageKind::Arm, "scenes/dock.recite:11:1#then", "dock"),
            (CoverageKind::Line, "clerk", "dock"),
            (CoverageKind::Arm, "scenes/dock.recite:11:1#else", "dock"),
            (CoverageKind::Arm, "scenes/dock.recite:14:1#fog", "dock"),
            (CoverageKind::Line, "fog", "dock"),
            (CoverageKind::Arm, "scenes/dock.recite:14:1#_", "dock"),
            (CoverageKind::Line, "clear", "dock"),
        ]
    );
    let fog = item(&report, "scenes/dock.recite:14:1#fog");
    assert_eq!(fog.location.start.line(), 15);
    assert!(
        report
            .items()
            .iter()
            .all(|item| item.state == CoverageState::Unobserved)
    );
}

#[test]
fn states_separate_visited_offered_and_unobserved_units() {
    let dialogue = compile();
    let report = coverage_report(
        &dialogue,
        &start(),
        &[dock_run(&dialogue, RunOutcome::Completed)],
    )
    .expect("report");

    let state = |key: &str| item(&report, key).state;
    assert_eq!(state("start"), CoverageState::Visited);
    assert_eq!(state("dock"), CoverageState::Visited);
    assert_eq!(state("home"), CoverageState::OfferedOnly);
    assert_eq!(item(&report, "home").observed_by, [0]);
    assert_eq!(state("clerk"), CoverageState::Unobserved);
    assert_eq!(
        state("scenes/dock.recite:11:1#else"),
        CoverageState::Visited
    );
    assert_eq!(
        state("scenes/dock.recite:11:1#then"),
        CoverageState::Unobserved
    );
    assert_eq!(state("scenes/dock.recite:14:1#fog"), CoverageState::Visited);
    assert_eq!(
        state("scenes/dock.recite:14:1#_"),
        CoverageState::Unobserved
    );
    let choices = report.counts(CoverageKind::Choice);
    assert_eq!(
        (choices.total, choices.visited, choices.offered_only),
        (2, 1, 1)
    );
    assert!(report.is_complete());
}

#[test]
fn a_run_that_stops_early_leaves_the_report_partial() {
    let dialogue = compile();
    for outcome in [
        RunOutcome::StoppedAtLimit { limit: 6 },
        RunOutcome::Failed(RunFailure::MissingCondition {
            query: "ready()".to_owned(),
        }),
    ] {
        let report =
            coverage_report(&dialogue, &start(), &[dock_run(&dialogue, outcome)]).expect("report");
        assert!(!report.is_complete());
    }
}

#[test]
fn unmet_requirements_name_the_fixtures_that_reached_the_block() {
    let dialogue = compile();
    let report = coverage_report(
        &dialogue,
        &start(),
        &[dock_run(&dialogue, RunOutcome::Completed)],
    )
    .expect("report");

    let unmet = report.unmet(&[
        CoverageUnit::Line(LineId::new("fog").expect("id")),
        CoverageUnit::Line(LineId::new("clerk").expect("id")),
        CoverageUnit::Choice(ChoiceId::new("home").expect("id")),
        CoverageUnit::Arm(ArmKey::parse("scenes/dock.recite:11:1#then")),
        CoverageUnit::Block(BlockId::new("cellar").expect("id")),
    ]);

    let reasons = unmet
        .iter()
        .map(|unmet| (unmet.unit.key(), &unmet.reason))
        .collect::<Vec<_>>();
    assert_eq!(
        reasons,
        [
            (
                "clerk",
                &UnmetReason::NotVisited {
                    state: CoverageState::Unobserved,
                    entered_block_by: vec![0],
                }
            ),
            (
                "home",
                &UnmetReason::NotVisited {
                    state: CoverageState::OfferedOnly,
                    entered_block_by: vec![0],
                }
            ),
            (
                "scenes/dock.recite:11:1#then",
                &UnmetReason::NotVisited {
                    state: CoverageState::Unobserved,
                    entered_block_by: vec![0],
                }
            ),
            ("cellar", &UnmetReason::NotInDialogue),
        ]
    );
}

#[test]
fn identity_changes_when_a_fixture_changes() {
    let dialogue = compile();
    let run = dock_run(&dialogue, RunOutcome::Completed);
    let first = coverage_report(&dialogue, &start(), std::slice::from_ref(&run)).expect("report");
    let again = coverage_report(&dialogue, &start(), std::slice::from_ref(&run)).expect("report");
    assert_eq!(first, again);

    let edited = FixtureRun {
        fixture: fixture("fixtures/dock.toml", "dock, edited"),
        ..run
    };
    let stale = coverage_report(&dialogue, &start(), &[edited]).expect("report");
    assert_ne!(first.identity(), stale.identity());
    assert_eq!(first.items(), stale.items());
}

#[test]
fn runs_from_different_blocks_reach_what_any_of_them_reached() {
    let dialogue = compile();
    let dock = dock_run(&dialogue, RunOutcome::Completed);
    let if_statement = statement(&dialogue, |kind| {
        matches!(kind, CompiledStatementKind::If { .. })
    });
    let from_dock = FixtureRun {
        fixture: fixture("fixtures/ready.toml", "ready"),
        observations: vec![
            branch(if_statement, BranchArm::Then),
            Observation::Line(LineId::new("clerk").expect("id")),
            Observation::Offered(ChoiceId::new("home").expect("id")),
        ],
        outcome: RunOutcome::Completed,
        steps: 2,
    };

    let reached = reached(&dialogue, &[dock, from_dock]);

    for line in ["ask", "fog", "clerk"] {
        assert!(reached.delivered(&LineId::new(line).expect("id")), "{line}");
    }
    assert!(!reached.delivered(&LineId::new("clear").expect("id")));
    assert!(reached.selected(&ChoiceId::new("dock").expect("id")));
    assert!(
        !reached.selected(&ChoiceId::new("home").expect("id")),
        "offered only"
    );
    let arms = reached.arms();
    assert_eq!((arms.visited, arms.total), (3, 4));
}
