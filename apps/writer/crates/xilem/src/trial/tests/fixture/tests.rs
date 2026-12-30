use super::*;
use crate::{
    tests::support::mounted::{Drive, Logic, ViewHarness, field},
    workspaces::tests::ToolDriver,
};
use std::fs;
use xilem::masonry::core::{
    TextEvent,
    keyboard::{Key, KeyState, KeyboardEvent, NamedKey},
};

const MANIFEST: &str = "format_version = 1\n[project]\ncontent_set = \"tests\"\nversion = \"1\"\n[discovery]\nfixtures = [\"tests/*.toml\"]\n[[scenes]]\nid = \"opening\"\nasset = \"build/tests.recitec\"\nblock = \"start\"\nparticipants = [\"mara\"]\n";

fn press<L: Logic<Writer>>(mounted: &mut ViewHarness<Writer, L>, key: NamedKey) {
    let field = mounted.get(field("Fixture name"));
    let harness = mounted.harness_mut();
    harness.focus_on(field);
    harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Named(key),
        ..KeyboardEvent::default()
    }));
    mounted.settle();
}

#[test]
fn an_unfinished_edit_takes_focus_before_the_previous_runs_fixture_offer() {
    use crate::app::{App, tests::gallery_page};
    use crate::native_host::keyboard::Keyboard;
    use crate::tests::support::mounted::mount;

    let directory = project(SOURCE).unwrap();
    fs::write(directory.path().join("recite.project.toml"), MANIFEST).unwrap();
    let mut writer = open(&directory).unwrap();
    install(&mut writer).unwrap();
    let mut mounted = mount(App::with_writer(writer), gallery_page);
    let mut keyboard = Keyboard::default();
    mounted.activate("Continue preview");
    mounted.settle_with(|root| keyboard.synchronize(root));
    let fixture = mounted.id("Save run as fixture");
    assert_eq!(mounted.harness().focused_widget_id(), Some(fixture));

    mounted.activate("Return to writing");
    mounted.replace_text("Manuscript", "Unfinished.");
    mounted.activate("Try scene");
    mounted.settle_with(|root| keyboard.synchronize(root));
    let recovery = mounted.id("Return to unfinished edit");
    assert_eq!(mounted.harness().focused_widget_id(), Some(recovery));
    assert!(mounted.shows_text("Save run as fixture"));
}

#[test]
fn a_finished_run_is_named_and_saved_in_place() {
    let directory = project(SOURCE).unwrap();
    fs::write(directory.path().join("recite.project.toml"), MANIFEST).unwrap();
    let mut mounted = mount_writer(open(&directory).unwrap());
    install(mounted.state_mut()).unwrap();
    mounted.settle();
    assert!(!mounted.shows_text("Save run as fixture"));
    mounted.activate("Continue preview");
    let mut tools = ToolDriver::new(mounted.state_mut());

    mounted.activate("Save run as fixture");
    tools.finish(mounted.state_mut());
    mounted.settle();
    press(&mut mounted, NamedKey::Escape);
    assert!(!mounted.shows_text("Save fixture"));

    mounted.activate("Save run as fixture");
    tools.finish(mounted.state_mut());
    mounted.settle();
    mounted.replace_text("Fixture name", "a/b");
    mounted.activate("Save fixture");
    tools.finish(mounted.state_mut());
    mounted.settle();
    assert!(mounted.shows_text("Error: Give the fixture a file name, without a folder."));

    mounted.replace_text("Fixture name", "hello");
    press(&mut mounted, NamedKey::Enter);
    tools.finish(mounted.state_mut());
    mounted.settle();
    assert!(mounted.shows_text("Saved as tests/hello.toml."));
    assert!(mounted.shows_text("Open fixture"));
    assert_eq!(
        fs::read_to_string(directory.path().join("tests/hello.toml")).unwrap(),
        "[dialogue]\nscene = \"opening\"\n"
    );
}
