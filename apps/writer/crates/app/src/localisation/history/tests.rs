use super::*;
use crate::localisation::tests::SOURCE;
use crate::{test_support as support, workspaces::tests::ToolDriver};
use recite_writer_session::location::Screen as LinkedScreen;
use std::fmt::Write as _;
use std::fs;
use tokio::sync::mpsc;

#[test]
fn ordinary_catalogue_history_restores_query_filter_and_entry_after_checked_publication() {
    let directory = support::project(SOURCE).unwrap();
    let po = (1..=18).fold(String::new(), |mut out, index| {
        let _ = write!(
            out,
            "msgctxt \"line_{index}\"\nmsgid \"Hello {index}\"\nmsgstr \"\"\n\n"
        );
        out
    });
    fs::write(directory.path().join("fr.po"), po).unwrap();
    let mut writer = support::open(&directory).unwrap();
    let mut tools = ToolDriver::new(&mut writer);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut jobs) = mpsc::unbounded_channel();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    writer.open_localisation();
    writer.localisation.path = directory.path().join("fr.po").display().to_string();
    writer.open_catalogue_path();
    tools.finish(&mut writer);
    for query in ["H", "Hello"] {
        writer.set_catalogue_query(query.into());
    }
    // "H" ran as it was typed; "Hello" waited for it and ran once it returned.
    tools.finish(&mut writer);
    writer.localisation.query.filter = Filter::Attention;
    writer.search_catalogue();
    tools.finish(&mut writer);
    // A narrower search is a second queue location; the list scrolls rather than paging.
    writer.set_catalogue_query("Hello 1".into());
    tools.finish(&mut writer);
    let queue = writer.current_location();
    assert_eq!(
        (queue.screen, queue.query.as_str(), queue.attention),
        (LinkedScreen::Translations, "Hello 1", true)
    );
    let key = EntryKey {
        catalogue: writer.localisation.slot.identity().unwrap().clone(),
        id: writer.localisation.queue.rows[0].id,
    };
    writer.inspect_translation(&key);
    tools.finish(&mut writer);
    let entry = writer.current_location();
    assert_eq!(entry.screen, LinkedScreen::Entry);
    assert_eq!(
        writer.navigation.history.step(false).unwrap().location(),
        &queue
    );
    writer.history_step(false);
    let completed = jobs.try_recv().unwrap().execute();
    writer.cancel_navigation();
    drop(writer.accept_navigation(completed));
    assert_eq!(writer.current_location(), entry);
    assert_eq!(
        writer.navigation.history.step(false).unwrap().location(),
        &queue
    );
    for screen in [
        LinkedScreen::Translations,
        LinkedScreen::Translations,
        LinkedScreen::Write,
    ] {
        writer.history_step(false);
        support::finish_navigation(&mut writer, &mut jobs).unwrap();
        assert_eq!(
            writer.current_location().screen,
            screen,
            "{}",
            writer.status
        );
        if writer.current_location().catalogue.is_some() {
            assert_eq!(writer.current_location(), queue);
        }
    }
    assert!(writer.navigation.history.step(false).is_none());
    for _ in 0..3 {
        writer.history_step(true);
        support::finish_navigation(&mut writer, &mut jobs).unwrap();
    }
    assert_eq!(writer.current_location(), entry);
    assert!(writer.navigation.history.step(true).is_none());
    writer.history_step(false);
    let completed = jobs.try_recv().unwrap().execute();
    writer.return_to_writing();
    drop(writer.accept_navigation(completed));
    assert_eq!(writer.current_location().screen, LinkedScreen::Write);
    assert_eq!(
        writer.navigation.history.step(false).unwrap().location(),
        &entry
    );
}

#[test]
fn typing_filters_the_queue_and_text_typed_during_a_query_runs_after_it() {
    let directory = support::project(SOURCE).unwrap();
    let po = (1..=6).fold(String::new(), |mut out, index| {
        let _ = write!(
            out,
            "msgctxt \"line_{index}\"\nmsgid \"Hello {index}\"\nmsgstr \"\"\n\n"
        );
        out
    }) + "msgctxt \"other\"\nmsgid \"Farewell\"\nmsgstr \"\"\n";
    fs::write(directory.path().join("fr.po"), po).unwrap();
    let mut writer = support::open(&directory).unwrap();
    let mut tools = ToolDriver::new(&mut writer);
    writer.open_localisation();
    writer.localisation.path = directory.path().join("fr.po").display().to_string();
    writer.open_catalogue_path();
    tools.finish(&mut writer);
    writer.set_catalogue_query("Fare".into());
    assert!(
        writer.workspaces.tools.busy(),
        "the first keystroke queries at once"
    );
    writer.set_catalogue_query("Farewell".into());
    // Finishing the first query also runs the text typed while it ran.
    tools.finish(&mut writer);
    assert!(!writer.workspaces.tools.busy());
    assert!(!writer.localisation.query_pending);
    let rows = &writer.localisation.queue.rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, "Farewell");
}
