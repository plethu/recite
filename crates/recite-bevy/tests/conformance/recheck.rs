use super::*;

#[test]
fn recheck_prompt_applies_conditions_changed_after_the_prompt_arrived() -> TestResult<()> {
    let (mut app, handle) = app_with_surface()?;
    register_trusts(&mut app, false);
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    let opening = send(&mut app, &mut cursor, start(handle, None))?;
    assert_eq!(locked_route_available(&opening), Some(false));

    // The game handles the immediate effect that arrived with the prompt, and its state changes.
    register_trusts(&mut app, true);
    let rechecked = send(&mut app, &mut cursor, ReciteRequest::RecheckPrompt)?;

    assert_eq!(locked_route_available(&rechecked), Some(true));
    let chosen = send(
        &mut app,
        &mut cursor,
        ReciteRequest::SelectChoice(ChoiceId::new("j12cqy0").expect("choice")),
    )?;
    assert!(matches!(chosen.value, ReciteOutputValue::Dialogue(_)));
    Ok(())
}

/// Whether the output's prompt offers `j12cqy0` as available.
fn locked_route_available(output: &ReciteOutput) -> Option<bool> {
    let ReciteOutputValue::Dialogue(events) = &output.value else {
        return None;
    };
    events.iter().rev().find_map(|event| match event {
        DialogueEvent::Prompt { choices, .. } => choices
            .iter()
            .find(|choice| choice.id.as_str() == "j12cqy0")
            .map(|choice| choice.availability.is_available()),
        _ => None,
    })
}
