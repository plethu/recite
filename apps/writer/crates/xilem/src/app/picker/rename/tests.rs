#![allow(unused_imports)]
use super::*;
use crate::Phase;
use crate::Writer;
use crate::app::picker;
use crate::app::tests::gallery_page;
use crate::session::Session;
use crate::tests::support::mounted::mount_with;
use recite_config::WriterCommand;
use recite_writer_session::startup::{LaunchOptions, Startup};
use std::fmt::Write as _;
use std::path::PathBuf;
use xilem::masonry::testing::TestHarnessParams;

#[test]
fn rename_beat_choices_keep_native_result_cost_bounded_as_the_scene_grows() {
    let mut baseline = None;
    let mut whole_app_baseline = None;
    for count in [8, 40, 1024, 1040] {
        let mut source = ":: start default\n-> END\n".to_owned();
        for index in 1..count {
            let _ = write!(source, ":: beat_{index:04}\n-> END\n");
        }
        let directory = support::project(&source).unwrap();
        let mut app = App::with_writer(support::open(&directory).unwrap());
        let writer = app.writer.as_mut().unwrap();
        writer.choose_beat_to_rename();
        app.open_editor_choices();
        assert_eq!(app.picker.as_ref().unwrap().total, count);
        assert_eq!(app.picker.as_ref().unwrap().mode(), Mode::RenameBeat);
        let mut mounted = mount_with(
            app,
            gallery_page,
            TestHarnessParams::DEFAULT.with_size((1280, 800)),
        );
        let lines = super::mounted_results(&mut mounted);
        assert!(
            (1..=super::MOUNTED_RESULTS).contains(&lines),
            "{lines} rename choices mounted for {count} beats"
        );
        let tree = mounted.harness().access_tree();
        let mut pending = vec![tree.state().root()];
        let mut nodes = 0;
        while let Some(node) = pending.pop() {
            nodes += 1;
            pending.extend(node.children());
        }
        if matches!(count, 40 | 1040) {
            assert_eq!(
                *whole_app_baseline.get_or_insert(nodes),
                nodes,
                "retained workspace and dialog stay bounded once sidebar pagination is present"
            );
        }
        let mut pending = vec![tree.state().root()];
        let dialog = loop {
            let node = pending.pop().expect("native chooser dialog");
            if node.role() == accesskit::Role::Dialog {
                break node;
            }
            pending.extend(node.children());
        };
        let mut pending = vec![dialog];
        let mut result_nodes = 0;
        while let Some(node) = pending.pop() {
            result_nodes += 1;
            pending.extend(node.children());
        }
        // Past what the list mounts at once, more beats cost the dialog nothing.
        if count > super::MOUNTED_RESULTS {
            assert_eq!(
                *baseline.get_or_insert(result_nodes),
                result_nodes,
                "result cost remains constant across the sidebar pagination boundary"
            );
        }
        let app = mounted.state_mut();
        app.filter_picker("beat_0007".into());
        assert_eq!(app.picker.as_ref().unwrap().total, 1);
        app.activate_picker(0);
        assert!(app.picker.is_none());
        // Choosing asks Script to select the beat; nothing is renamed until its field is typed.
        let writer = app.writer.as_ref().unwrap();
        assert_eq!(writer.session.model().document().source(), source);
    }
}
