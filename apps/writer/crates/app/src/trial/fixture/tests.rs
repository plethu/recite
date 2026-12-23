use super::*;
use crate::test_support::open;
use crate::workspaces::tools::tests::Driver;
use recite_compiler::authoring::RunOutcome;
use recite_core::ScalarValue;
use recite_writer_model::{ConditionValue, EffectAck, PreviewSetup, ProjectFixture};
use std::fs;

const SCENE: &str = concat!(
    ":: desk default\n",
    "> bind=(name:string=$guest) @hello\n  Evening, {name}.\n",
    "  ? requires=(booked(guest)) @key\n    My key, please.\n    -> stairs\n",
    "  ? @wait\n    One moment.\n    -> desk\n",
    ":: stairs\n",
    "! blocking light(stairs)\n",
    "> bind=(floor:int=$floor) @floor\n  Floor {floor}.\n",
    "-> END\n",
);
const MANIFEST: &str = concat!(
    "format_version = 1\n",
    "[project]\ncontent_set = \"inn\"\nversion = \"1\"\n",
    "[discovery]\nfixtures = [\"checks/**/*.toml\"]\n",
    "[[scenes]]\nid = \"arrival\"\nasset = \"build/inn.recitec\"\nblock = \"desk\"\n",
    "participants = [\"clerk\"]\n",
);

fn project(manifest: &str) -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("recite.project.toml"), manifest).unwrap();
    fs::write(directory.path().join("scene.recite"), SCENE).unwrap();
    directory
}

fn play(writer: &mut Writer) {
    let mut setup = PreviewSetup::default();
    for (name, value) in [
        ("guest", ScalarValue::String("Ada".into())),
        ("floor", ScalarValue::Integer(3)),
        ("elsewhere", ScalarValue::Boolean(true)),
    ] {
        setup.values.insert(name.into(), value);
    }
    writer.trial.visible = true;
    let prepared = writer
        .session
        .model()
        .preview_request()
        .unwrap()
        .prepare(setup)
        .unwrap();
    assert!(writer.session.accept_preview(prepared).is_ok());
    let session = &mut writer.session;
    session
        .resolve_preview(ConditionValue::Bool(false))
        .unwrap();
    session
        .advance_preview(Some(OfferedChoice::new(1)))
        .unwrap();
    session.resolve_preview(ConditionValue::Bool(true)).unwrap();
    session
        .advance_preview(Some(OfferedChoice::new(0)))
        .unwrap();
    session.acknowledge_preview(EffectAck::Completed).unwrap();
    session.advance_preview(None).unwrap();
    assert!(!writer.offers_run_fixture(), "the run is still going");
    writer.session.advance_preview(None).unwrap();
    assert!(writer.offers_run_fixture());
}

fn propose(writer: &mut Writer) -> Driver {
    let mut tools = Driver::new(writer);
    writer.propose_run_fixture();
    tools.finish(writer);
    tools
}

fn naming(writer: &Writer) -> &Naming {
    match writer.run_fixture() {
        Some(Stage::Naming(naming)) => naming,
        _ => panic!("the run has no name field: {}", writer.status),
    }
}

#[test]
fn a_finished_run_becomes_a_fixture_that_coverage_plays_to_the_end() {
    let directory = project(MANIFEST);
    let mut writer = open(&directory).unwrap();
    play(&mut writer);
    let mut tools = propose(&mut writer);
    assert_eq!(naming(&writer).name, "arrival");
    writer.save_run_fixture();
    tools.finish(&mut writer);
    assert!(matches!(
        writer.run_fixture(),
        Some(Stage::Saved(Saved { key, selected: true })) if key == "checks/arrival.toml"
    ));
    let path = directory.path().join("checks/arrival.toml");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        concat!(
            "[dialogue]\n",
            "scene = \"arrival\"\n",
            "choices = [\"wait\", \"key\"]\n",
            "\n",
            "[conditions]\n",
            "\"booked(guest)\" = [false, true]\n",
            "\n",
            "[effects]\n",
            "auto_ack_blocking = true\n",
            "\n",
            "[interpolation_values]\n",
            "floor = { int = 3 }\n",
            "guest = { string = \"Ada\" }\n",
        )
    );
    let scenes = recite_config::discover_project(directory.path())
        .unwrap()
        .manifest()
        .source()
        .manifest()
        .scenes
        .clone();
    let coverage = writer
        .session
        .model()
        .coverage_request()
        .unwrap()
        .run(
            "desk",
            &scenes,
            &[ProjectFixture {
                key: "checks/arrival.toml".into(),
                path,
            }],
        )
        .unwrap();
    let outcomes = coverage.report.runs().map(|run| run.0).collect::<Vec<_>>();
    assert_eq!(outcomes, [&RunOutcome::Completed]);
}

#[test]
fn a_name_in_use_is_refused_and_the_file_kept() {
    let directory = project(MANIFEST);
    fs::create_dir(directory.path().join("checks")).unwrap();
    let taken = directory.path().join("checks/arrival.toml");
    fs::write(&taken, "# mine\n").unwrap();
    let mut writer = open(&directory).unwrap();
    play(&mut writer);
    let mut tools = propose(&mut writer);
    assert_eq!(naming(&writer).name, "arrival-2");
    for (name, refusal) in [
        ("arrival.toml", "already exists"),
        ("../arrival", "without a folder"),
        (" ", "without a folder"),
    ] {
        writer.name_run_fixture(name.into());
        assert!(naming(&writer).refusal.is_none());
        writer.save_run_fixture();
        tools.finish(&mut writer);
        let shown = naming(&writer).refusal.as_deref().unwrap();
        assert!(shown.contains(refusal), "{name}: {shown}");
    }
    assert_eq!(fs::read_to_string(taken).unwrap(), "# mine\n");
}

#[test]
fn a_run_that_starts_no_scene_says_why_it_cannot_be_saved() {
    let directory = project(&MANIFEST.replace("block = \"desk\"", "block = \"stairs\""));
    let mut writer = open(&directory).unwrap();
    play(&mut writer);
    propose(&mut writer);
    assert!(matches!(
        writer.run_fixture(),
        Some(Stage::Refused(why)) if why.contains("No scene in recite.project.toml starts at desk")
    ));
}

#[test]
fn a_fixture_the_project_does_not_select_says_so() {
    let directory = project(&MANIFEST.replace("fixtures = [\"checks/**/*.toml\"]\n", ""));
    let mut writer = open(&directory).unwrap();
    play(&mut writer);
    let mut tools = propose(&mut writer);
    writer.save_run_fixture();
    tools.finish(&mut writer);
    assert!(matches!(
        writer.run_fixture(),
        Some(Stage::Saved(Saved { key, selected: false })) if key == "tests/arrival.toml"
    ));
}

#[test]
fn an_answer_for_a_run_since_replaced_is_dropped() {
    let directory = project(MANIFEST);
    let mut writer = open(&directory).unwrap();
    play(&mut writer);
    let mut tools = Driver::new(&mut writer);
    writer.propose_run_fixture();
    tools.complete_after(&mut writer, |writer| writer.trial.fixture = None);
    assert!(writer.run_fixture().is_none());
    assert!(!writer.run_fixture_blocked());
}
