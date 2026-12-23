use recite_writer_model::{
    OfferedChoice, PreparedPreview, PreviewRequest, PreviewSetup, PreviewTurn, View, Workbench,
};

const SOURCE: &str =
    ":: start default\n> @w3xnt5r\n  Hello.\n-> END\n:: other\n> @rbgkhpf\n  Other.\n-> END\n";

#[test]
fn prepared_trials_are_send_and_remain_fixed_after_an_edit()
-> Result<(), Box<dyn std::error::Error>> {
    fn send<T: Send>() {}
    send::<PreviewRequest>();
    send::<PreparedPreview>();
    let mut model = Workbench::new(SOURCE)?;
    let request = model.preview_request()?;
    let prepared = std::thread::spawn(move || {
        request
            .prepare(PreviewSetup::default())
            .map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "worker panic")??;
    assert!(model.accept_preview(prepared).is_ok());
    assert_eq!(model.preview_page().ok_or("page")?.text, "Hello.");
    model.select(View::Source)?;
    model.set_draft(SOURCE.replace("Hello.", "Changed."));
    model.apply()?;
    assert!(model.preview_stale());
    assert_eq!(model.preview_page().ok_or("page")?.text, "Hello.");
    Ok(())
}

#[test]
fn draft_selection_revision_and_reopened_identity_reject_without_replacing_run()
-> Result<(), Box<dyn std::error::Error>> {
    let mut model = Workbench::new(SOURCE)?;
    model.start_preview()?;
    let request = model.preview_request()?;
    let mut reopened = Workbench::new(SOURCE)?;
    assert!(
        reopened
            .accept_preview(request.prepare(PreviewSetup::default())?)
            .is_err()
    );
    model.select(View::Source)?;
    model.set_draft(SOURCE.replace("Hello.", "Draft."));
    assert!(model.preview_request().is_err());
    assert!(
        model
            .accept_preview(request.prepare(PreviewSetup::default())?)
            .is_err()
    );
    model.discard();
    model.inspect_block("other")?;
    assert!(
        model
            .accept_preview(request.prepare(PreviewSetup::default())?)
            .is_err()
    );
    assert_eq!(model.preview_page().ok_or("old page")?.text, "Hello.");
    model.select(View::Source)?;
    model.set_draft(SOURCE.replace("Hello.", "Accepted."));
    model.apply()?;
    assert!(
        model
            .accept_preview(request.prepare(PreviewSetup::default())?)
            .is_err()
    );
    Ok(())
}

#[test]
fn no_op_save_refresh_keeps_prepared_analysis_current() -> Result<(), Box<dyn std::error::Error>> {
    let mut model = Workbench::new(SOURCE)?;
    let request = model.preview_request()?;
    model.refresh_project(Default::default())?;
    assert!(request.is_current(&model));
    assert!(
        model
            .accept_preview(request.prepare(PreviewSetup::default())?)
            .is_ok()
    );
    Ok(())
}

#[test]
fn a_preview_keeps_a_transcript_of_shown_lines_and_chosen_replies()
-> Result<(), Box<dyn std::error::Error>> {
    let mut model = Workbench::new(recite_writer_model::FIXTURE)?;
    model.start_preview()?;
    assert_eq!(model.preview_transcript(), []);
    let mut expected = Vec::new();
    for _ in 0..10 {
        let page = model.preview_page().ok_or("page")?;
        if !page.choices.is_empty() || page.ended {
            break;
        }
        let text = page.text.clone();
        let speaker = page.speaker.clone();
        model.advance_preview(None)?;
        if !text.is_empty() {
            expected.push(PreviewTurn {
                text,
                speaker,
                reply: None,
            });
        }
    }
    let page = model.preview_page().ok_or("page")?;
    let reply = page.choices.first().ok_or("a reply")?.text.clone();
    // A prompt without a line of its own leaves no heading in the transcript, only the reply.
    expected.push(PreviewTurn {
        text: if page.prompt {
            String::new()
        } else {
            page.text.clone()
        },
        speaker: page.speaker.clone(),
        reply: Some(reply),
    });
    model.advance_preview(Some(OfferedChoice::new(0)))?;
    assert_eq!(model.preview_transcript(), expected.as_slice());
    // Each shown line keeps who spoke it, as the script names them.
    assert_eq!(expected[0].speaker.as_deref(), Some("alice"));
    // A new preview starts a new transcript.
    model.start_preview()?;
    assert_eq!(model.preview_transcript(), []);
    Ok(())
}
