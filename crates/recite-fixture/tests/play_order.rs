//! `[dialogue] choices` lists the replies in the order the scene is played.

use std::path::Path;

use recite_compiler::authoring::{
    FixtureIdentity, Observation, ReplyFailure, RunFailure, RunOutcome,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::ChoiceId;
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    canonical_source_fingerprint,
};
use recite_fixture::{RuntimeFixture, observe_coverage};

/// Two prompts with no line of their own in one block, which no `[choices]` key can tell apart.
const DESK: &str = "\
:: desk default speaker=captain

> @intro
  Road's shut.

:if signed()
  ? requires=(paid()) @more
    More.
    -> desk
  ? @done
    Done.
    -> END
:else
  ? @accept
    I'll go.
    -> desk
  ? @later
    Later.
    -> END
";

fn compile() -> CompiledDialogue {
    let report = compile_inputs(
        [CompileInput::new("src/desk.recite", DESK)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("build/desk.recitec").expect("asset id"),
            SourceMapId::new("build/desk.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

fn run(paid: bool, choices: &str) -> (RunOutcome, Vec<Observation>) {
    let source = format!(
        "[dialogue]\nchoices = {choices}\n[conditions]\n\"signed()\" = [false, true, false]\n\"paid()\" = {paid}\n"
    );
    let fixture = RuntimeFixture::parse(Path::new("f.toml"), &source).expect("fixture");
    let identity = FixtureIdentity {
        path: "f.toml".to_owned(),
        fingerprint: canonical_source_fingerprint(&source),
        locale: None,
        catalogues: Vec::new(),
    };
    let run = observe_coverage(&compile(), "desk", &fixture, identity, None, 100).expect("run");
    (run.outcome, run.observations)
}

fn failure(paid: bool, choices: &str) -> ReplyFailure {
    match run(paid, choices).0 {
        RunOutcome::Failed(RunFailure::Reply(failure)) => failure,
        outcome => panic!("expected a reply failure, got {outcome:?}"),
    }
}

#[test]
fn prompts_that_share_a_block_and_have_no_line_run_in_order() {
    let (outcome, observations) = run(true, r#"["accept", "more", "later"]"#);
    assert_eq!(outcome, RunOutcome::Completed);
    let selected: Vec<_> = observations
        .iter()
        .filter_map(|observation| match observation {
            Observation::Selected(choice) => Some(choice.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(selected, ["accept", "more", "later"]);
}

#[test]
fn a_reply_for_another_prompt_names_both() {
    assert_eq!(
        failure(true, r#"["done"]"#).to_string(),
        "at src/desk.recite:14 the next reply should be one of `accept`, `later`; \
         the fixture lists `done`, which belongs to the prompt at :7"
    );
    assert_eq!(
        failure(true, r#"["axcept"]"#).to_string(),
        "at src/desk.recite:14 the next reply should be one of `accept`, `later`; \
         the fixture lists `axcept`, which the dialogue doesn't have"
    );
}

#[test]
fn a_list_that_ends_early_counts_the_visits() {
    assert_eq!(
        failure(true, r#"["accept"]"#).to_string(),
        "at src/desk.recite:7 the next reply should be one of `more`, `done`, \
         but the fixture lists no more"
    );
    assert_eq!(
        failure(true, r#"["accept", "more"]"#).to_string(),
        "at src/desk.recite:14 the next reply should be one of `accept`, `later`; \
         the prompt was reached again, but the fixture lists only 1 reply for it"
    );
}

#[test]
fn a_reply_whose_requirement_fails_stops_the_run() {
    let failure = failure(false, r#"["accept", "more"]"#);
    assert!(
        matches!(&failure, ReplyFailure::Unavailable { reply, .. } if reply.as_str() == "more"),
        "{failure}"
    );
}

#[test]
fn replies_left_when_the_scene_ends_are_an_error() {
    assert_eq!(
        failure(true, r#"["later", "more", "done"]"#),
        ReplyFailure::LeftOver {
            replies: ["more", "done"]
                .map(|id| ChoiceId::new(id).expect("id"))
                .to_vec()
        }
    );
}

#[test]
fn both_forms_in_one_fixture_are_refused() {
    let error = RuntimeFixture::parse(
        Path::new("f.toml"),
        "[dialogue]\nchoices = [\"later\"]\n[choices]\ndesk = \"later\"\n",
    )
    .expect_err("two lists of replies");
    assert!(error.to_string().contains("keep only one"), "{error}");
}
