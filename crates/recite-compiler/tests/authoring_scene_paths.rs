#![cfg(test)]

use std::fmt::Write as _;

use recite_compiler::authoring::{
    CoverageUnit, DialoguePaths, FixtureIdentity, FixtureRun, Observation, PlayAnswer, RunOutcome,
    ScenePaths, coverage_report,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::{
    BranchArm, CompiledAssetId, CompiledDialogue, CompiledStatementKind, CompilerVersion,
    SchemaFingerprint, SourceMapId, StatementIndex, canonical_source_fingerprint,
};
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};
use recite_core::{BlockId, ChoiceId, Diagnostic, LineId};

const SCHEMA: &str = r#"{
  "schema_version": 1,
  "types": {"sky": {"kind": "enum", "values": ["fog", "clear"]}},
  "conditions": {"weather": {"params": [], "returns": "enum:sky"}}
}"#;

fn compile(source: &str, schema: Option<&ProjectSchema>) -> CompiledDialogue {
    let report = CompileRequest::new(
        [CompileInput::new("quay.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("quay.recitec").expect("asset id"),
            SourceMapId::new("quay.recitec.map").expect("map id"),
            schema.map_or(
                SchemaFingerprint::NoSchema,
                ProjectSchema::canonical_fingerprint,
            ),
        ),
        schema,
    )
    .asset()
    .expect("compile does not hard fail");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

fn entry() -> BlockId {
    BlockId::new("start").expect("block id")
}

fn line(id: &str) -> CoverageUnit {
    CoverageUnit::Line(LineId::new(id).expect("line id"))
}

fn follow<'p, 'a>(whole: &'p DialoguePaths<'a>) -> ScenePaths<'p, 'a> {
    whole.scene(&entry()).expect("paths")
}

fn findings(paths: &ScenePaths<'_, '_>, dialogue: &CompiledDialogue) -> Vec<String> {
    let report = coverage_report(dialogue, &entry(), &[]).expect("report");
    paths
        .findings(&report)
        .iter()
        .map(|found| summary(&found.diagnostic))
        .collect()
}

/// `<code>:<line> <message>`, then the line and condition behind each reason given.
fn summary(finding: &Diagnostic) -> String {
    let mut summary = format!(
        "{}:{} {}",
        finding.code.as_str().trim_prefix("RECITE_PROJECT"),
        finding.span.start.line(),
        finding.message
    );
    let record = finding.record().expect("record");
    let record = serde_json::to_value(&record).expect("record is JSON");
    for related in record["related"].as_array().expect("related") {
        write!(
            summary,
            " <- {} {}",
            related["span"]["start"]["line"],
            related["presentation"]["arguments"]["condition"]["value"]
                .as_str()
                .expect("condition")
        )
        .expect("write to a string");
    }
    summary
}

#[test]
fn a_branch_an_earlier_one_rules_out_is_proved_dead_with_the_reason() {
    let dialogue = compile(
        concat!(
            ":: start default\n",
            ":if fed(cat) or fed(dog)\n",
            "  > @calm\n",
            "    Quiet.\n",
            ":else\n",
            "  :if tired()\n",
            "    -> nap\n",
            "  :if fed(cat)\n",
            "    > @purr\n",
            "      Purring.\n",
            ":: nap\n",
            ":if fed(dog)\n",
            "  > @snore\n",
            "    Snoring.\n",
        ),
        None,
    );
    let whole = DialoguePaths::new(&dialogue, None);
    let paths = follow(&whole);
    assert_eq!(
        findings(&paths, &dialogue),
        [
            "013:8 this branch never runs: `fed(cat)` can't be true here <- 2 not (fed(cat) or fed(dog))",
            "013:12 this branch never runs: `fed(dog)` can't be true here <- 2 not (fed(cat) or fed(dog))",
        ]
    );
    assert!(!paths.reaches(&line("purr")));
    assert!(!paths.reaches(&line("snore")));
    assert!(paths.reaches(&line("calm")));
}

#[test]
fn a_condition_may_change_once_the_game_handles_an_event() {
    let scene = |between: &str| {
        format!(
            ":: start default\n:if not open()\n  {between}\n  :if open()\n    > @in\n      In.\n"
        )
    };
    for (between, reachable) in [
        ("> @wait\n    Wait.", true),
        ("! blocking knock()", true),
        ("! immediate knock()", true),
        ("! deferred knock()", false),
    ] {
        let dialogue = compile(&scene(between), None);
        assert_eq!(
            follow(&DialoguePaths::new(&dialogue, None)).reaches(&line("in")),
            reachable,
            "{between}"
        );
    }
}

#[test]
fn a_choice_is_ruled_out_by_its_own_requirement_alone() {
    let dialogue = compile(
        concat!(
            ":: start default\n",
            ":if not ready()\n",
            "  > @ask\n",
            "    Well?\n",
            "    ? requires=(ready()) @later\n",
            "      Later.\n",
            "      -> END\n",
            "    ? requires=(ready() and not ready()) @never\n",
            "      Never.\n",
            "      -> END\n",
            "    ? @now\n",
            "      Now.\n",
            "      -> END\n",
        ),
        None,
    );
    let whole = DialoguePaths::new(&dialogue, None);
    let paths = follow(&whole);
    let choice = |id: &str| CoverageUnit::Choice(ChoiceId::new(id).expect("choice id"));
    assert_eq!(
        findings(&paths, &dialogue),
        ["014:8 choice `never` is never available: `ready() and not ready()` can't be true"]
    );
    assert!(!paths.reaches(&choice("never")));
    assert!(paths.reaches(&choice("later")));
    assert!(
        paths.plays([&choice("later")]).count() == 0,
        "only checking the waiting prompt again frees it"
    );
    assert_eq!(paths.plays([&choice("now")]).count(), 1);
}

#[test]
fn a_wildcard_is_dead_only_when_the_dialogue_was_compiled_with_the_schema_that_closes_it() {
    let source = concat!(
        ":: start default\n",
        ":match weather()\n",
        "  :case fog\n",
        "    > @fog\n",
        "      Fog.\n",
        "  :case clear\n",
        "    > @clear\n",
        "      Clear.\n",
        "  :case _\n",
        "    > @odd\n",
        "      Odd.\n",
    );
    let schema = load_schema_manifest_str("schema.json", SCHEMA)
        .schema
        .expect("schema");
    let checked = compile(source, Some(&schema));
    let whole = DialoguePaths::new(&checked, Some(&schema));
    let closed = follow(&whole);
    assert_eq!(
        findings(&closed, &checked),
        ["013:9 this branch never runs: `weather() != fog, clear` can't be true here"]
    );
    assert!(!closed.reaches(&line("odd")));

    assert!(follow(&DialoguePaths::new(&checked, None)).reaches(&line("odd")));
    let unchecked = compile(source, None);
    let whole = DialoguePaths::new(&unchecked, Some(&schema));
    let open = follow(&whole);
    assert!(open.reaches(&line("odd")));
    let plays = open.plays([&line("odd")]).collect::<Vec<_>>();
    assert_eq!(
        plays[0].legs[0].answers[0].1,
        PlayAnswer::Variant("other".to_owned())
    );
}

#[test]
fn a_scene_that_cannot_end_is_reported_where_it_is_entered() {
    let dialogue = compile(
        concat!(
            ":: start default\n",
            "> @ask\n",
            "  Which way?\n",
            "  ? @out\n",
            "    Out.\n",
            "    -> END\n",
            "  ? @in\n",
            "    In.\n",
            "    -> maze\n",
            ":: maze\n",
            "> @lost\n",
            "  Lost.\n",
            "-> deeper\n",
            ":: deeper\n",
            "> @still\n",
            "  Still lost.\n",
            "-> maze\n",
        ),
        None,
    );
    let whole = DialoguePaths::new(&dialogue, None);
    let paths = follow(&whole);
    assert_eq!(
        findings(&paths, &dialogue),
        ["015:10 the scene can't end once it enters block `maze`"]
    );
    assert!(paths.reaches(&line("still")));
    assert_eq!(paths.plays([&line("still")]).count(), 0);
}

#[test]
fn a_loop_without_an_event_is_reported_once_with_what_keeps_it_going() {
    let dialogue = compile(
        concat!(
            ":: start default\n",
            "> @hello\n",
            "  Hello.\n",
            "-> wait\n",
            ":: wait\n",
            ":if ready()\n",
            "  -> END\n",
            "-> check\n",
            ":: check\n",
            ":if late()\n",
            "  > @late\n",
            "    Late.\n",
            "-> wait\n",
        ),
        None,
    );
    assert_eq!(
        findings(&follow(&DialoguePaths::new(&dialogue, None)), &dialogue),
        [concat!(
            "016:5 block `wait` can repeat without pausing for the game",
            " <- 6 not ready() <- 10 not late()"
        )]
    );
}

/// Each `:if` doubles the ways through, so the walk stops telling them apart.
#[test]
fn a_scene_too_tangled_to_follow_exactly_proves_less_and_never_wrongly() {
    let mut source = ":: start default\n".to_owned();
    for index in 0..40 {
        write!(source, ":if c{index}()\n  ! deferred note()\n").expect("write to a string");
    }
    source.push_str(concat!(
        ":if a()\n",
        "  :if a()\n",
        "    > @both\n",
        "      Both.\n",
        "  :else\n",
        "    > @clash\n",
        "      Clash.\n",
        ":if b() and not b()\n",
        "  > @never\n",
        "    Never.\n",
        "> @last\n",
        "  Last.\n",
    ));
    let dialogue = compile(&source, None);
    let whole = DialoguePaths::new(&dialogue, None);
    let paths = follow(&whole);
    for id in ["both", "clash", "last"] {
        assert!(paths.reaches(&line(id)), "{id}");
    }
    assert!(!paths.reaches(&line("never")));
}

#[test]
fn a_branch_a_fixture_took_anyway_is_not_called_dead() {
    let dialogue = compile(
        concat!(
            ":: start default\n",
            ":if not open()\n",
            "  :if open()\n",
            "    > @in\n",
            "      In.\n",
        ),
        None,
    );
    let inner = dialogue
        .statements
        .iter()
        .rposition(|statement| matches!(statement.kind, CompiledStatementKind::If { .. }))
        .expect("inner branch");
    let run = FixtureRun {
        fixture: FixtureIdentity {
            path: "flips.toml".to_owned(),
            fingerprint: canonical_source_fingerprint(""),
            locale: None,
            catalogues: Vec::new(),
        },
        observations: vec![Observation::TookBranch {
            statement: StatementIndex::new(u32::try_from(inner).expect("index")),
            arm: BranchArm::Then,
        }],
        outcome: RunOutcome::Completed,
        steps: 1,
    };
    let report = coverage_report(&dialogue, &entry(), &[run]).expect("report");
    assert_eq!(
        follow(&DialoguePaths::new(&dialogue, None))
            .findings(&report)
            .len(),
        0
    );
    assert_eq!(
        findings(&follow(&DialoguePaths::new(&dialogue, None)), &dialogue).len(),
        1
    );
}

#[test]
fn one_play_reaches_all_it_can_before_another_starts() {
    let mut source = ":: start default\n".to_owned();
    for index in 0..5 {
        write!(
            source,
            ":if met({index})\n  > @old{index}\n    Hello again.\n:else\n  > @new{index}\n    Hello.\n"
        )
        .expect("write to a string");
    }
    let dialogue = compile(&source, None);
    let report = coverage_report(&dialogue, &entry(), &[]).expect("report");
    let units = report
        .items()
        .iter()
        .map(|item| &item.unit)
        .collect::<Vec<_>>();
    let whole = DialoguePaths::new(&dialogue, None);
    let plays = follow(&whole)
        .plays(units.iter().copied())
        .collect::<Vec<_>>();
    assert_eq!(plays.len(), 2);
    assert_eq!(
        plays.iter().map(|play| play.reaches.len()).sum::<usize>(),
        units.len()
    );
}

/// Seven things that each need one of six places, no two the same, which a search can't settle.
fn too_hard_to_settle() -> String {
    let at = |thing: usize, place: usize| format!("at({thing}, {place})");
    let mut parts = (0..7)
        .map(|thing| {
            let places = (0..6).map(|place| at(thing, place)).collect::<Vec<_>>();
            format!("({})", places.join(" or "))
        })
        .collect::<Vec<_>>();
    for place in 0..6 {
        for thing in 0..7 {
            for other in thing + 1..7 {
                parts.push(format!(
                    "not ({} and {})",
                    at(thing, place),
                    at(other, place)
                ));
            }
        }
    }
    parts.join(" and ")
}

#[test]
fn a_loop_or_endless_block_is_reported_only_when_play_is_known_to_enter_it() {
    let mut tangled = String::new();
    for index in 0..40 {
        write!(tangled, ":if c{index}()\n  ! deferred note()\n").expect("write to a string");
    }
    let gates = [
        format!("{tangled}:if a()\n  :if not a()\n    -> trap\n"),
        format!(":if {}\n  -> trap\n", too_hard_to_settle()),
    ];
    for gate in gates {
        for trap in [":if z()\n  -> trap\n", "> @lost\n  Lost.\n-> trap\n"] {
            let source =
                format!(":: start default\n{gate}> @last\n  Last.\n-> END\n:: trap\n{trap}");
            let dialogue = compile(&source, None);
            assert_eq!(
                findings(&follow(&DialoguePaths::new(&dialogue, None)), &dialogue),
                [""; 0],
                "{source}"
            );
        }
    }
}

#[test]
fn lines_that_can_each_be_skipped_share_a_play() {
    let mut source = ":: start default\n".to_owned();
    for index in 0..400 {
        write!(source, ":if met({index})\n  > @l{index}\n    Hello.\n").expect("write to a string");
    }
    let dialogue = compile(&source, None);
    let report = coverage_report(&dialogue, &entry(), &[]).expect("report");
    let units = report
        .items()
        .iter()
        .map(|item| &item.unit)
        .collect::<Vec<_>>();
    let whole = DialoguePaths::new(&dialogue, None);
    let plays = follow(&whole)
        .plays(units.iter().copied())
        .collect::<Vec<_>>();
    assert!(plays.len() <= 3, "{} plays", plays.len());
    assert_eq!(
        plays.iter().map(|play| play.reaches.len()).sum::<usize>(),
        units.len()
    );
}

#[test]
fn a_match_with_only_a_wildcard_gives_no_reason() {
    let dialogue = compile(
        concat!(
            ":: start default\n",
            ":match mood()\n",
            "  :case _\n",
            "    -> start\n",
        ),
        None,
    );
    assert_eq!(
        findings(&follow(&DialoguePaths::new(&dialogue, None)), &dialogue),
        [
            "015:1 the scene can't end once it enters block `start`",
            "016:1 block `start` can repeat without pausing for the game",
        ]
    );
}
