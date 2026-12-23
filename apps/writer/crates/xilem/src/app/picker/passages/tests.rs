use super::*;
use crate::tests::support::mounted::mount_with;
use recite_writer_session::location::Location;
use std::fmt::Write as _;
use xilem::masonry::testing::TestHarnessParams;

fn long_beat(passages: usize) -> String {
    let mut source = String::from(":: start default\n");
    for n in 1..=passages {
        let _ = write!(source, "> @line_{n}\n  Courier {n} waits in the café.\n");
    }
    source.push_str("-> END\n");
    source
}

#[test]
fn saved_text_and_current_beat_lookup_open_the_matching_off_page_passage() {
    for mode in [Search::ProjectText, Search::Passages] {
        let directory = support::project(&long_beat(40)).unwrap();
        let mut app = App::with_writer(support::open(&directory).unwrap());
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (sender, mut jobs) = async_mpsc::unbounded_channel();
        let writer = app.writer.as_mut().unwrap();
        writer.navigation.sender = Some(sender);
        writer.navigation.runtime = Some(runtime.handle().clone());
        writer.change(|model| {
            model.set_draft("Keep this outgoing draft.".into());
            Ok(())
        });
        app.open_picker(mode);
        app.filter_picker("Courier 39".into());
        assert_eq!(app.picker.as_ref().unwrap().matches.len(), 1);
        app.activate_picker(0);
        assert!(app.picker.is_none());
        let writer = app.writer.as_mut().unwrap();
        support::finish_navigation(writer, &mut jobs).unwrap();
        assert_eq!(
            writer.session.model().view(),
            &recite_writer_model::View::Passage(format!("line_{}", 39))
        );
        assert_eq!(writer.reading.window.start(), 32);
        assert_eq!(
            writer.reading.selected_passage().unwrap().text,
            "Courier 39 waits in the café."
        );
        assert!(
            writer
                .session
                .model()
                .document()
                .source()
                .contains("Keep this outgoing draft.")
        );
        writer.reading.window = Default::default();
        app.open_picker(mode);
        app.filter_picker("Courier 39".into());
        app.activate_picker(0);
        let writer = app.writer.as_mut().unwrap();
        support::finish_navigation(writer, &mut jobs).unwrap();
        assert_eq!(
            writer.reading.window.start(),
            32,
            "reopening the selected passage reveals its page again"
        );
    }
}

#[test]
fn accepted_navigation_selects_the_destination_without_opening_other_documents() {
    let directory = support::project(&long_beat(40)).unwrap();
    for n in 0..9 {
        let source = (0..20).fold(String::new(), |mut source, beat| {
            let _ = write!(source, ":: beat_{beat}\n-> END\n");
            source
        });
        std::fs::write(directory.path().join(format!("other_{n}.recite")), source).unwrap();
    }
    let mut app = App::with_writer(support::open(&directory).unwrap());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, mut jobs) = async_mpsc::unbounded_channel();
    let writer = app.writer.as_mut().unwrap();
    writer.navigation.sender = Some(sender);
    writer.navigation.runtime = Some(runtime.handle().clone());
    writer.navigate(crate::navigation::Target::Location(Location {
        document: "other_8.recite".into(),
        beat: Some("beat_18".into()),
        ..Location::default()
    }));
    support::finish_navigation(writer, &mut jobs).unwrap();
    assert!(
        writer
            .session
            .project()
            .unwrap()
            .current()
            .path()
            .ends_with("other_8.recite")
    );
    assert_eq!(writer.reading.selected.as_deref(), Some("beat_18"));
    assert_eq!(writer.session.project().unwrap().sessions().count(), 2);
}

#[test]
fn long_beat_lookup_shares_prose_and_keeps_native_result_mounting_constant() {
    let mut mounted_counts = Vec::new();
    for passages in [40, 1040] {
        let directory = support::project(&long_beat(passages)).unwrap();
        let mut app = App::with_writer(support::open(&directory).unwrap());
        app.open_picker(Search::Passages);
        app.filter_picker("Courier".into());
        assert_eq!(app.picker.as_ref().unwrap().matches.len(), passages);
        let mut mounted = mount_with(
            app,
            |app: &mut App| view::picker(app),
            TestHarnessParams::DEFAULT.with_size((1280, 800)),
        );
        let tree = mounted.harness().access_tree();
        let mut pending = vec![tree.state().root()];
        let mut nodes = 0;
        while let Some(node) = pending.pop() {
            nodes += 1;
            pending.extend(node.children());
        }
        let lines = super::mounted_results(&mut mounted);
        assert!(
            (1..=super::MOUNTED_RESULTS).contains(&lines),
            "{lines} result lines mounted for {passages} passages"
        );
        mounted_counts.push(nodes);
        let app = mounted.state_mut();
        let preview = app
            .picker
            .as_ref()
            .unwrap()
            .previews
            .get(0)
            .unwrap()
            .as_ptr();
        app.step_picker(true);
        app.step_picker(true);
        assert_eq!(
            app.picker
                .as_ref()
                .unwrap()
                .previews
                .get(0)
                .unwrap()
                .as_ptr(),
            preview
        );
        // Every listed match has its snippet, not only those near the active one.
        let picker = app.picker.as_ref().unwrap();
        assert!(picker.previews.get(5).unwrap().contains("Courier 6"));
        app.filter_picker(format!("Courier {passages}"));
        let picker = app.picker.as_ref().unwrap();
        assert_eq!(picker.matches.len(), 1);
        assert!(
            picker
                .previews
                .get(0)
                .unwrap()
                .contains(&format!("Courier {passages}"))
        );
        assert!(picker.previews.get(1).is_none());
        let Item::Passage { passage, .. } = &picker.matches[0].of(&picker.entries).item else {
            panic!("accepted passage result");
        };
        let original = app
            .writer
            .as_ref()
            .unwrap()
            .reading
            .rows
            .iter()
            .find_map(|row| match &row.content {
                crate::reading::Content::Passage {
                    passage: original, ..
                } if original.id == passage.id => Some(original),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            passage.text,
            format!("Courier {passages} waits in the café.")
        );
        assert_eq!(passage.text.as_ptr(), original.text.as_ptr());
    }
    assert_eq!(mounted_counts[0], mounted_counts[1]);
}

#[test]
fn partial_word_lookup_previews_the_late_matching_text() {
    let text = format!(
        "{}İstanbul's Courier’s packet waits.",
        "A quiet hallway. ".repeat(500)
    );
    let source = format!(":: start default\n> @ffee6p8\n  {text}\n-> END\n");
    let directory = support::project(&source).unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.open_picker(Search::Passages);
    for query in ["cour", "cour pack", "courier’s", "İST"] {
        app.filter_picker(query.into());
        let picker = app.picker.as_ref().unwrap();
        assert_eq!(picker.matches.len(), 1);
        let excerpt = picker.previews.get(0).unwrap();
        assert!(
            excerpt.contains("İstanbul's Courier’s packet"),
            "{query}: {excerpt}"
        );
        assert!(excerpt.starts_with("… "));
    }
    app.open_picker(Search::ProjectText);
    app.filter_picker("cour".into());
    assert_eq!(
        app.picker.as_ref().unwrap().total,
        0,
        "saved search keeps complete-word matching"
    );
}

#[test]
fn speaker_only_saved_search_keeps_its_matching_context_visible() {
    let source = ":: start default\n> speaker=mara @ffee6p8\n  The station is quiet.\n-> END\n";
    let directory = support::project(source).unwrap();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.open_picker(Search::ProjectText);
    app.filter_picker("mara".into());
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.total, 1);
    // The speaker the search matched stays beside the location, kept whole.
    let heading = picker.entries[0].found.as_ref().unwrap().heading("mara");
    assert_eq!(heading.text, "scene · start · mara");
    assert_eq!(picker.entries[0].detail, "The station is quiet.");
}

/// A one-scene project of `scene` whose schema declares `speakers`.
/// A one-scene project whose schema declares `speakers`, a JSON object's members.
fn speakers_project(speakers: &str, scene: &str) -> tempfile::TempDir {
    support::schema_project(
        &format!(r#"{{"schema_version":1,"speakers":{{{speakers}}}}}"#),
        scene,
    )
    .unwrap()
}

/// A project whose speaker `npc_ferry` is named "Ferryman" and `mara` "Mara Venn".
fn named_speakers() -> tempfile::TempDir {
    speakers_project(
        r#""npc_ferry":{"display_name":"Ferryman"},"mara":{"display_name":"Mara Venn"}"#,
        ":: start default\n> speaker=npc_ferry @ffee6p8\n  The tide is out.\n> speaker=mara @bqyvpqq\n  The tide turns.\n-> END\n",
    )
}

#[test]
fn a_result_found_by_a_speaker_s_id_shows_the_id_its_name_hides() {
    let directory = named_speakers();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.open_picker(Search::ProjectText);
    app.filter_picker("npc_ferry".into());
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.total, 1);
    let entry = &picker.entries[0];
    let heading = entry.found.as_ref().unwrap().heading("npc_ferry");
    assert_eq!(heading.text, "scene · start · Ferryman (npc_ferry)");
    // The id is muted with its brackets and marked alone; the name, which the query didn't
    // match, isn't marked.
    assert_eq!(&heading.text[heading.id.clone().unwrap()], "(npc_ferry)");
    let marked: Vec<_> = heading
        .marks
        .iter()
        .map(|mark| &heading.text[mark.clone()])
        .collect();
    assert_eq!(marked, ["npc_ferry"]);
    assert_eq!(
        entry.spoken(Some("The tide is out.")),
        "scene · start · Ferryman, npc_ferry, The tide is out."
    );
}

#[test]
fn a_result_marks_a_speaker_only_where_the_query_matched_it() {
    let directory = named_speakers();
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.open_picker(Search::ProjectText);
    // Found by its words, a line's speaker is shown by name alone and left unmarked.
    app.filter_picker("tide".into());
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.total, 2);
    let heading = picker.entries[0].found.as_ref().unwrap().heading("tide");
    assert_eq!(heading.text, "scene · start · Ferryman");
    assert!(heading.marks.is_empty() && heading.id.is_none());
    // Found by a word of its display name, the name is marked there and the id stays hidden.
    app.filter_picker("venn".into());
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.total, 1);
    let heading = picker.entries[0].found.as_ref().unwrap().heading("venn");
    assert_eq!(heading.text, "scene · start · Mara Venn");
    assert_eq!(&heading.text[heading.marks[0].clone()], "Venn");
    assert!(heading.id.is_none());
    // Found by an id its name already shows, the name is marked where it shows it.
    app.filter_picker("mara".into());
    let picker = app.picker.as_ref().unwrap();
    let heading = picker.entries[0].found.as_ref().unwrap().heading("mara");
    assert_eq!(heading.text, "scene · start · Mara Venn");
    assert_eq!(&heading.text[heading.marks[0].clone()], "Mara");
    assert!(heading.id.is_none());
}

#[test]
fn a_result_found_by_a_shared_name_s_id_marks_it_in_the_name() {
    let directory = speakers_project(
        r#""guard_a":{"display_name":"Guard"},"guard_b":{"display_name":"Guard"}"#,
        ":: start default\n> speaker=guard_a @ffee6p8\n  Halt.\n> speaker=guard_b @bqyvpqq\n  Who goes there?\n-> END\n",
    );
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.open_picker(Search::ProjectText);
    app.filter_picker("guard_a".into());
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.total, 1);
    let entry = &picker.entries[0];
    let heading = entry.found.as_ref().unwrap().heading("guard_a");
    assert_eq!(heading.text, "scene · start · Guard (guard_a)");
    assert_eq!(&heading.text[heading.marks[0].clone()], "guard_a");
    assert!(heading.id.is_none());
    assert_eq!(
        entry.spoken(Some("Halt.")),
        "scene · start · Guard (guard_a), Halt."
    );
}

#[test]
fn a_result_s_quote_marks_the_query_s_words_whole() {
    let directory = speakers_project(
        r#""lea":{"display_name":"Léa"}"#,
        ":: start default\n> speaker=lea @ffee6p8\n  Leave the carts by the leaning wall.\n-> END\n",
    );
    let mut app = App::with_writer(support::open(&directory).unwrap());
    app.open_picker(Search::ProjectText);
    let quoted = |app: &mut App, query: &str| {
        app.filter_picker(query.into());
        let entry = &app.picker.as_ref().unwrap().entries[0];
        let found = entry.found.as_ref().unwrap();
        found
            .quote
            .iter()
            .map(|mark| entry.detail[mark.clone()].to_owned())
            .collect::<Vec<_>>()
    };
    // Found by who says it, so nothing in the line is marked, though its words start with it.
    assert_eq!(quoted(&mut app, "lea"), [""; 0]);
    assert_eq!(quoted(&mut app, "carts wall"), ["carts", "wall"]);
}

#[test]
fn a_single_speaker_keeps_its_id_beside_its_name() {
    let directory = speakers_project(
        r#""npc_ferry":{"display_name":"Ferryman"}"#,
        ":: start default\n> speaker=npc_ferry @ffee6p8\n  The tide is out.\n-> END\n",
    );
    let mut writer = support::open(&directory).unwrap();
    writer.choose_speaker("ffee6p8".into());
    let mut app = App::with_writer(writer);
    app.open_editor_choices();
    let picker = app.picker.as_ref().expect("speaker picker");
    assert_eq!(picker.entries.len(), 1);
    // The id tells speakers apart rather than naming a kind of result, so even one shows it.
    assert!(!picker.one_kind());
}
