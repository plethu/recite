use recite_writer_model::{PassageKind, View, WRITER_EXAMPLES};

#[test]
fn the_first_project_beat_is_a_valid_undoable_entry() -> Result<(), Box<dyn std::error::Error>> {
    use recite_writer_model::Document;
    let mut document = Document::new("# A blank scene\n")?;
    let original = document.source().to_owned();
    document.add_beat(
        document.revision(),
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    assert!(document.source().contains(":: new_beat_1 default\n"));
    assert_eq!(document.diagnostics(), []);
    let first = document.source().to_owned();
    document.undo()?;
    assert_eq!(document.source(), original);
    document.redo()?;
    assert_eq!(document.source(), first);
    document.add_beat(
        document.revision(),
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    assert!(document.source().contains(":: new_beat_2\n"));
    assert_eq!(document.diagnostics(), []);
    Ok(())
}

#[test]
fn a_blank_scene_in_an_existing_project_does_not_add_another_default()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_compiler::authoring::SavedDocument;
    use recite_core::DocumentKey;
    use recite_writer_model::{Document, ProjectContext};
    let mut document = Document::in_project(
        DocumentKey::new("blank.recite")?,
        "",
        ProjectContext {
            documents: vec![SavedDocument::new(
                DocumentKey::new("entry.recite")?,
                ":: start default\n-> END\n",
            )],
            schema: None,
            ..Default::default()
        },
    )?;
    document.add_beat(
        document.revision(),
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    assert!(document.source().contains(":: new_beat_1\n"));
    assert!(!document.source().contains("default"));
    assert_eq!(document.diagnostics(), []);
    Ok(())
}

#[test]
fn creation_supplies_a_missing_default_even_when_other_beats_already_exist()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_compiler::authoring::SavedDocument;
    use recite_core::DocumentKey;
    use recite_writer_model::{Document, ProjectContext};
    for source in ["", ":: local\n-> END\n"] {
        let mut document = Document::in_project(
            DocumentKey::new("scene.recite")?,
            source,
            ProjectContext {
                documents: vec![SavedDocument::new(
                    DocumentKey::new("other.recite")?,
                    ":: sibling\n-> END\n",
                )],
                schema: None,
                ..Default::default()
            },
        )?;
        document.add_beat(
            document.revision(),
            &mut recite_core::StableIdGenerator::seeded(1),
        )?;
        assert!(document.source().contains(":: new_beat_1 default\n"));
        assert_eq!(document.diagnostics(), []);
        document.add_beat(
            document.revision(),
            &mut recite_core::StableIdGenerator::seeded(1),
        )?;
        assert_eq!(document.source().matches(" default").count(), 1);
        document.undo()?;
        document.undo()?;
        assert_eq!(document.source(), source);
    }
    Ok(())
}

#[test]
fn additions_are_unique_and_undoable_without_rewriting_existing_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let mut session = WRITER_EXAMPLES[2].open()?;
    let original = session.document().source().to_owned();
    let ids: Vec<_> = session
        .document()
        .passages()?
        .into_iter()
        .map(|p| p.id.clone())
        .collect();
    session.add_beat(&mut recite_core::StableIdGenerator::seeded(1))?;
    assert_eq!(session.selected_block()?.as_deref(), Some("new_beat_1"));
    let added = session.document().source().to_owned();
    session.undo()?;
    assert_eq!(session.document().source(), original);
    session.redo()?;
    assert_eq!(session.document().source(), added);
    session.add_beat(&mut recite_core::StableIdGenerator::seeded(1))?;
    assert_eq!(session.selected_block()?.as_deref(), Some("new_beat_2"));
    for id in ids {
        assert!(session.document().passages()?.iter().any(|p| p.id == id));
    }
    Ok(())
}

#[test]
fn adding_a_reply_preserves_the_continuation_and_can_be_rewired()
-> Result<(), Box<dyn std::error::Error>> {
    let mut session = WRITER_EXAMPLES[2].open()?;
    let original = session.document().source().to_owned();
    session.add_choice(&mut recite_core::StableIdGenerator::seeded(1))?;
    let reply = session.selected()?.ok_or("reply")?;
    assert!(
        matches!(reply.kind, PassageKind::Choice { destination: Some(ref target) } if target == "END")
    );
    assert!(!session.document().source().contains(
        "
-> END"
    ));
    session.attribute("last_tram")?;
    assert!(session.document().source().contains("  -> last_tram"));
    session.undo()?;
    session.undo()?;
    assert_eq!(session.document().source(), original);
    Ok(())
}

#[test]
fn line_insertions_precede_branching_and_survive_source_roundtrip()
-> Result<(), Box<dyn std::error::Error>> {
    let mut session = WRITER_EXAMPLES[0].open()?;
    session.add_line(&mut recite_core::StableIdGenerator::seeded(1))?;
    session.set_draft("One more thing.".into());
    session.apply()?;
    let source = session.document().source();
    assert!(
        source.find("One more thing.").ok_or("new prose")?
            < source.find("? @ask_work").ok_or("choice")?
    );
    let inserted = source.to_owned();
    session.select(View::Source)?;
    session.show_script()?;
    assert_eq!(session.document().source(), inserted);
    Ok(())
}

#[test]
fn renaming_updates_incoming_returns_but_keeps_passage_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let mut session = WRITER_EXAMPLES[0].open()?;
    let original = session.document().source().to_owned();
    let ids: Vec<_> = session
        .document()
        .passages()?
        .into_iter()
        .map(|p| p.id.clone())
        .collect();
    session.rename_beat("front_desk")?;
    assert!(session.document().source().contains(":: front_desk"));
    assert!(session.document().source().contains("-> front_desk"));
    assert!(!session.document().source().contains("-> relay_desk"));
    assert_eq!(
        session
            .document()
            .passages()?
            .into_iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>(),
        ids
    );
    session.undo()?;
    assert_eq!(session.document().source(), original);
    assert_eq!(session.selected_block()?.as_deref(), Some("relay_desk"));
    Ok(())
}

#[test]
fn linear_continuation_can_connect_a_new_beat_without_a_choice()
-> Result<(), Box<dyn std::error::Error>> {
    let mut session = WRITER_EXAMPLES[2].open()?;
    session.add_beat(&mut recite_core::StableIdGenerator::seeded(1))?;
    session.inspect_block("last_tram")?;
    session.set_continuation("new_beat_1")?;
    assert!(session.document().source().contains("\n-> new_beat_1"));
    assert!(
        !session
            .document()
            .passages()?
            .iter()
            .any(|p| matches!(p.kind, PassageKind::Choice { .. }))
    );
    session.undo()?;
    assert!(!session.document().source().contains("-> new_beat_1"));
    Ok(())
}

#[test]
fn generated_beat_names_respect_other_project_documents() -> Result<(), Box<dyn std::error::Error>>
{
    use recite_compiler::authoring::SavedDocument;
    use recite_core::DocumentKey;
    use recite_writer_model::{Document, ProjectContext, Workbench};

    let other = ":: new_beat_1\n-> END\n\n:: new_beat_3\n-> END\n";
    let context = ProjectContext {
        documents: vec![SavedDocument::new(DocumentKey::new("other.recite")?, other)],
        schema: None,
        ..Default::default()
    };
    let document = Document::in_project(
        DocumentKey::new("current.recite")?,
        ":: start default\n-> END\n",
        context,
    )?;
    let mut session = Workbench::from_document(document, None)?;
    for expected in ["new_beat_2", "new_beat_4"] {
        session.add_beat(&mut recite_core::StableIdGenerator::seeded(1))?;
        assert_eq!(session.selected_block()?.as_deref(), Some(expected));
        assert!(
            session.document().diagnostics().is_empty(),
            "{:?}",
            session.document().diagnostics()
        );
    }
    session.undo()?;
    session.add_beat(&mut recite_core::StableIdGenerator::seeded(1))?;
    assert_eq!(session.selected_block()?.as_deref(), Some("new_beat_4"));
    session.start_preview()?;
    Ok(())
}

#[test]
fn inserted_anchor_avoids_ids_in_other_documents() -> Result<(), Box<dyn std::error::Error>> {
    use recite_compiler::authoring::SavedDocument;
    use recite_core::DocumentKey;
    use recite_writer_model::{Document, ProjectContext};
    let mut document = Document::open(
        DocumentKey::new("current.recite")?,
        ":: start default\n-> END\n",
    )?;
    let first = document.add_line(
        document.revision(),
        "start",
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    document.undo()?;
    document.refresh_project(ProjectContext {
        documents: vec![SavedDocument::new(
            DocumentKey::new("other.recite")?,
            format!(":: elsewhere\n> @{first}\n  Existing.\n-> END\n"),
        )],
        schema: None,
        ..Default::default()
    })?;
    let second = document.add_line(
        document.revision(),
        "start",
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    assert_ne!(first, second);
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    Ok(())
}

#[test]
fn seeded_documents_insert_reproducible_ids() -> Result<(), Box<dyn std::error::Error>> {
    use recite_core::StableIdGenerator;
    use recite_writer_model::Document;
    let insert = || -> Result<_, Box<dyn std::error::Error>> {
        let mut document = Document::new(":: start default\n-> END\n")?;
        let mut ids = StableIdGenerator::seeded(5);
        let first = document.add_line(document.revision(), "start", &mut ids)?;
        let second = document.add_line(document.revision(), "start", &mut ids)?;
        Ok((first, second, document.source().to_owned()))
    };
    let (first, second, source) = insert()?;
    assert_ne!(first, second);
    assert_eq!(insert()?, (first, second, source));
    Ok(())
}

#[test]
fn new_beats_lines_and_replies_take_the_project_indent() -> Result<(), Box<dyn std::error::Error>> {
    use recite_core::{DocumentKey, Indent};
    use recite_writer_model::{Document, ProjectContext};
    let context = ProjectContext {
        indent: Indent::Tab,
        ..ProjectContext::default()
    };
    let source = ":: start default\n> @a1\n\tFirst.\n-> END\n";
    let mut document = Document::in_project(DocumentKey::new("current.recite")?, source, context)?;
    let mut ids = recite_core::StableIdGenerator::seeded(1);
    document.add_line(document.revision(), "start", &mut ids)?;
    document.add_choice(document.revision(), "start", &mut ids)?;
    document.add_beat(document.revision(), &mut ids)?;
    let text = document.source();
    assert_eq!(text.matches("\n\tNew dialogue.\n").count(), 2, "{text}");
    assert!(text.contains("\n\tNew choice.\n\t-> END\n"), "{text}");
    assert!(!text.lines().any(|line| line.starts_with(' ')), "{text}");
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    Ok(())
}

#[test]
fn an_inserted_passage_is_indented_as_its_neighbour() -> Result<(), Box<dyn std::error::Error>> {
    use recite_core::DocumentKey;
    use recite_writer_model::Document;
    let source = ":: start default\n> @a1\n\tFirst.\n? @c1\n\tAsk.\n\t-> END\n";
    let mut document = Document::open(DocumentKey::new("current.recite")?, source)?;
    let mut ids = recite_core::StableIdGenerator::seeded(1);
    let line = document.insert_after(document.revision(), "a1", &mut ids)?;
    let reply = document.insert_after(document.revision(), "c1", &mut ids)?;
    let text = document.source();
    assert!(
        text.contains(&format!("> @{line}\n\tNew dialogue.\n")),
        "{text}"
    );
    assert!(
        text.contains(&format!("? @{reply}\n\tNew choice.\n\t-> END\n")),
        "{text}"
    );
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    Ok(())
}

#[test]
fn insertions_after_a_passage_keep_its_neighbours_and_kind()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_core::DocumentKey;
    use recite_writer_model::Document;
    let source = ":: start default\n> @a1\n  First.\n\n> @a2\n  Second.\n? @c1\n  Ask.\n  -> END\n? @c2\n  Leave.\n  -> END\n";
    let mut document = Document::open(DocumentKey::new("current.recite")?, source)?;
    let line = document.insert_after(
        document.revision(),
        "a1",
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    let text = document.source().to_owned();
    let at = |needle: &str| text.find(needle).unwrap();
    assert!(at("First.") < at(&format!("@{line}")) && at(&format!("@{line}")) < at("Second."));
    assert!(
        text.contains(&format!("> @{line}\n  New dialogue.\n")),
        "{text}"
    );
    let reply = document.insert_after(
        document.revision(),
        "c1",
        &mut recite_core::StableIdGenerator::seeded(1),
    )?;
    let text = document.source().to_owned();
    let at = |needle: &str| text.find(needle).unwrap();
    assert!(at("Ask.") < at(&format!("@{reply}")) && at(&format!("@{reply}")) < at("Leave."));
    assert!(
        text.contains(&format!("? @{reply}\n  New choice.\n  -> END\n? @c2")),
        "{text}"
    );
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    document.undo()?;
    document.undo()?;
    assert_eq!(document.source(), source);
    assert!(
        document
            .insert_after(
                document.revision(),
                "missing",
                &mut recite_core::StableIdGenerator::seeded(1)
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn speakers_are_the_declared_ones_then_any_the_scene_uses() -> Result<(), Box<dyn std::error::Error>>
{
    use recite_core::DocumentKey;
    use recite_writer_model::Document;
    let document = Document::open(
        DocumentKey::new("current.recite")?,
        ":: start default\n> speaker=mara @a1\n  First.\n\n> speaker=ivo @a2\n  Second.\n\n> speaker=mara @a3\n  Third.\n-> END\n",
    )?;
    assert_eq!(document.speakers()?, ["mara", "ivo"]);
    Ok(())
}

fn speaker_context(speakers: &str) -> Result<recite_writer_model::ProjectContext, String> {
    let report = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        &format!(r#"{{"schema_version":1,"speakers":{{{speakers}}}}}"#),
    );
    Ok(recite_writer_model::ProjectContext {
        documents: Vec::new(),
        schema: Some(report.schema.ok_or("schema")?),
        ..Default::default()
    })
}

#[test]
fn declared_speakers_come_in_name_order_before_undeclared_ones()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_core::DocumentKey;
    use recite_writer_model::Document;
    let document = Document::in_project(
        DocumentKey::new("current.recite")?,
        ":: start default\n> speaker=mara @a1\n  First.\n\n> speaker=bell @a2\n  Second.\n-> END\n",
        speaker_context(r#""zed":{"display_name":"Anna"},"bell":{}"#)?,
    )?;
    assert_eq!(document.speakers()?, ["zed", "bell", "mara"]);
    Ok(())
}

#[test]
fn speaker_names_follow_the_schema_a_document_was_given() -> Result<(), Box<dyn std::error::Error>>
{
    use recite_compiler::authoring::CancellationToken;
    use recite_core::DocumentKey;
    use recite_writer_model::Document;
    let source = ":: start default\n> speaker=zed @a1\n  First.\n-> END\n";
    let mut document = Document::in_project(
        DocumentKey::new("current.recite")?,
        source,
        speaker_context(r#""zed":{"display_name":"Anna"}"#)?,
    )?;
    assert_eq!(document.speaker_names().name("zed"), "Anna");
    document.refresh_project(speaker_context(r#""zed":{"display_name":"Zed Marrow"}"#)?)?;
    assert_eq!(document.speaker_names().name("zed"), "Zed Marrow");
    let sibling = document.open_sibling_with_control(
        DocumentKey::new("sibling.recite")?,
        source,
        speaker_context(r#""zed":{"display_name":"Anna"}"#)?,
        &CancellationToken::new(),
    )?;
    assert_eq!(sibling.speaker_names().name("zed"), "Anna");
    Ok(())
}
