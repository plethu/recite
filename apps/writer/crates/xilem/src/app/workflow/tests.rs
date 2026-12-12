#![allow(unused_imports)]
use super::*;
use crate::Phase;
use crate::Writer;
use crate::app::picker;
use crate::session::Session;
use crate::{
    keyed::keyed,
    map::Workspace,
    tests::support::{
        self,
        mounted::{Drive, Logic, Query, ViewHarness, mount, selected, starting_with},
    },
    workspaces::{Screen, tests::finish_build},
};
use recite_config::WriterCommand;
use recite_writer_session::commands;
use recite_writer_session::startup::{LaunchOptions, Startup};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc as async_mpsc;
use xilem::{WidgetView, masonry::widgets::Passthrough};

fn surface(app: &mut App) -> impl WidgetView<App, Widget = Passthrough> + use<> {
    keyed((), view::app(app))
}
fn command<V: Logic<App>>(mounted: &mut ViewHarness<App, V>, command: WriterCommand) {
    let focused = mounted
        .state()
        .writer
        .as_ref()
        .unwrap()
        .attention
        .is_focused();
    let caption = commands::label(command, focused);
    mounted.activate("Commands");
    mounted.replace_text("Search query", &caption);
    mounted.activate(selected(caption.as_str()));
    assert!(mounted.state().picker.is_none(), "{caption} must execute");
}

#[test]
fn mounted_commands_compose_authoring_history_workspaces_and_explicit_save() {
    let original = ":: start default\n> @ffee6p8\n  Hello.\n-> END\n";
    let directory = support::project(original).unwrap();
    fs::write(directory.path().join("recite.project.toml"), "format_version=1\n[project]\nschema='schema.json'\n[[scenes]]\nid='start'\nasset='build/start.recitec'\nblock='start'\nparticipants=['mara']\n").unwrap();
    fs::write(
        directory.path().join("schema.json"),
        "{\"schema_version\":1,\"speakers\":{\"mara\":{\"display_name\":\"Mara\"}}}",
    )
    .unwrap();
    let app = App::with_writer(support::open(&directory).unwrap());
    let mut mounted = mount(app, surface);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut navigation) = async_mpsc::unbounded_channel();
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    let (sender, mut saves) = async_mpsc::unbounded_channel();
    writer.work.sender = Some(sender);
    mounted.replace_text("Manuscript", "Accepted through commands.");
    command(&mut mounted, WriterCommand::Apply);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    let accepted = mounted
        .state()
        .writer
        .as_ref()
        .unwrap()
        .session
        .model()
        .document()
        .source_snapshot();
    assert!(accepted.contains("Accepted through commands."));
    command(&mut mounted, WriterCommand::Undo);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    assert_eq!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .document()
            .source(),
        original
    );
    command(&mut mounted, WriterCommand::Redo);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    assert_eq!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .document()
            .source(),
        accepted.as_ref()
    );
    command(&mut mounted, WriterCommand::Split);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    assert_eq!(
        mounted.state().writer.as_ref().unwrap().map.workspace,
        Workspace::Split
    );
    command(&mut mounted, WriterCommand::Map);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    assert_eq!(
        mounted.state().writer.as_ref().unwrap().map.workspace,
        Workspace::Map
    );
    command(&mut mounted, WriterCommand::Script);
    mounted.settle();
    command(&mut mounted, WriterCommand::AddBeat);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    command(&mut mounted, WriterCommand::AddLine);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    command(&mut mounted, WriterCommand::AddReply);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    let structured = mounted
        .state()
        .writer
        .as_ref()
        .unwrap()
        .session
        .model()
        .document()
        .source_snapshot();
    assert_eq!(
        structured
            .lines()
            .filter(|line| line.starts_with(":: "))
            .count(),
        2
    );
    assert_eq!(
        structured
            .lines()
            .filter(|line| line.trim_start().starts_with("> "))
            .count(),
        3 // Add beat includes its first line; Add line contributes another.
    );
    assert_eq!(
        structured
            .lines()
            .filter(|line| line.trim_start().starts_with("? "))
            .count(),
        1
    );
    assert!(structured.contains("@ffee6p8"));
    assert_eq!(
        fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
        original
    );
    command(&mut mounted, WriterCommand::SaveAll);
    support::finish_work(mounted.state_mut().writer.as_mut().unwrap(), &mut saves).unwrap();
    mounted.settle();
    assert_eq!(
        fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
        structured.as_ref()
    );
    command(&mut mounted, WriterCommand::Declarations);
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    assert!(mounted.state().writer.as_ref().unwrap().workspaces.screen == Screen::Declarations);
    mounted
        .state_mut()
        .writer
        .as_mut()
        .unwrap()
        .return_to_writing();
    mounted.settle();
    // Rename beat in Commands asks which beat, then edits its heading in place; the writing
    // view stays.
    let caption = commands::label(WriterCommand::Rename, false);
    mounted.activate("Commands");
    mounted.replace_text("Search query", &caption);
    mounted.activate(selected(caption.as_str()));
    assert_eq!(
        mounted.state().picker.as_ref().map(|picker| picker.mode()),
        Some(picker::Mode::RenameBeat)
    );
    // The scene's one beat, `start`, is the picker's first.
    mounted.state_mut().activate_picker(0);
    // Script selects the chosen beat first where it was not selected.
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    mounted.settle();
    let writer = mounted.state().writer.as_ref().unwrap();
    assert!(writer.workspaces.screen == Screen::Write);
    assert!(writer.inline_rename().is_some());
    mounted.id("New beat id");
    mounted
        .state_mut()
        .writer
        .as_mut()
        .unwrap()
        .cancel_inline_rename();
    mounted.settle();
    // Build is a command: it runs from the writing view, which stays, and reports on a slip.
    command(&mut mounted, WriterCommand::Build);
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    assert!(writer.workspaces.screen == Screen::Write);
    finish_build(writer);
    mounted.settle();
    // The build options open on the result slip; the writing view stays.
    mounted.activate("Build options");
    mounted.settle();
    assert!(mounted.state().writer.as_ref().unwrap().workspaces.screen == Screen::Write);
    mounted.id("Build saved files");
    mounted
        .state_mut()
        .writer
        .as_mut()
        .unwrap()
        .dismiss_build_result();
    mounted.settle();
    mounted.activate("Workspace");
    mounted.activate("Projects");
    assert!(mounted.state().show_welcome());
    mounted.activate("Create a new project");
    mounted.type_text(
        "Project folder",
        directory.path().join("other-project").to_str().unwrap(),
    );
    mounted.type_text("Project name", "A new project");
    mounted.activate("Return to Writer");
    assert!(!mounted.state().show_welcome());
    assert!(mounted.state().keep_running());
    assert_eq!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .document()
            .source(),
        structured.as_ref()
    );
}

#[test]
fn mounted_project_text_pages_load_all_matches_and_apply_the_field_only_on_navigation() {
    let source = (0..130).fold(String::new(), |mut out, index| {
        let _ = write!(
            out,
            ":: beat{index:03}{}\n> @line_{index}\n  Shared needle{index:03}.\n-> END\n",
            if index == 0 { " default" } else { "" }
        );
        out
    });
    let directory = support::project(&source).unwrap();
    let app = App::with_writer(support::open(&directory).unwrap());
    let mut mounted = mount(app, surface);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut navigation) = async_mpsc::unbounded_channel();
    let writer = mounted.state_mut().writer.as_mut().unwrap();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    mounted.replace_text("Manuscript", "Typing before lookup.");
    mounted.activate("Workspace");
    mounted.activate("Find project text");
    mounted.type_text("Search query", "Shared");
    mounted.activate("Load more matches");
    assert!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .session
            .model()
            .has_draft()
    );
    assert!(!mounted.state().writer.as_ref().unwrap().navigation.busy());
    mounted.replace_text("Search query", "needle129");
    mounted.activate(selected(starting_with("scene · ")));
    assert!(mounted.state().picker.is_none());
    support::finish_navigation(
        mounted.state_mut().writer.as_mut().unwrap(),
        &mut navigation,
    )
    .unwrap();
    let model = mounted.state().writer.as_ref().unwrap().session.model();
    assert_eq!(model.selected_block().unwrap().as_deref(), Some("beat129"));
    assert!(!model.has_draft());
    assert!(model.document().source().contains("Typing before lookup."));
    assert_eq!(
        fs::read_to_string(directory.path().join("scene.recite")).unwrap(),
        source
    );
}
