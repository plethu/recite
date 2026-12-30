use bevy_ecs::message::Messages;
use recite_bevy::{
    ReciteAppExt, ReciteChoiceAccepted, ReciteRequest, ReciteSession, ReciteSessionOutput,
    ReciteSessionRequest,
};
use recite_core::ChoiceId;

use super::{Log, SHOP, app, chime, give, heard, load, write};

#[test]
fn ordinary_selections_do_not_install_a_scrollback_queue() {
    let mut app = app();
    let handle = load(
        &mut app,
        ":: shop default\n? @buy\n  Buy.\n  -> sold\n:: sold\n> @sale\n  Sold.\n-> END\n",
    );
    write(&mut app, ReciteRequest::start(handle));
    app.update();
    write(
        &mut app,
        ReciteRequest::SelectChoice(ChoiceId::new("buy").expect("choice")),
    );
    app.update();
    assert_eq!(heard(&mut app), ["Sold."]);
    assert!(
        !app.world()
            .contains_resource::<Messages<ReciteChoiceAccepted>>()
    );
}

#[test]
fn opt_in_choice_reports_the_entity_and_keeps_effects_in_output_order() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(give);
    let source = format!(
        ":: entry default\n> @ready\n  Ready?\n? echo=selected_text @enter\n  Yes.\n  -> start\n{}",
        SHOP.replace(":: start default", ":: start")
    );
    let handle = load(&mut app, &source);
    let session = app.world_mut().spawn(ReciteSession::default()).id();
    write(&mut app, ReciteRequest::start(handle.clone()));
    write(
        &mut app,
        ReciteSessionRequest::new(session, ReciteRequest::start(handle)),
    );
    app.update();

    let id = ChoiceId::new("enter").expect("choice ID");
    write(&mut app, ReciteRequest::SelectChoice(id.clone()));
    write(
        &mut app,
        ReciteSessionRequest::new(session, ReciteRequest::SelectChoiceForScrollback(id)),
    );
    app.update();
    let output_sequence = app
        .world_mut()
        .resource_mut::<Messages<ReciteSessionOutput>>()
        .drain()
        .last()
        .expect("selection output")
        .sequence;
    let accepted = app
        .world_mut()
        .resource_mut::<Messages<ReciteChoiceAccepted>>()
        .drain()
        .collect::<Vec<_>>();
    let [accepted] = <[_; 1]>::try_from(accepted).expect("only the opted-in choice");
    assert_eq!(accepted.session, Some(session));
    assert_eq!(accepted.sequence, output_sequence);
    assert_eq!(
        app.world().resource::<Log>().0,
        ["chime", "lamp x2", "chime", "lamp x2"]
    );
    app.update();
    assert_eq!(
        app.world().resource::<Log>().0,
        [
            "chime",
            "lamp x2",
            "chime",
            "lamp x2",
            "receipt x1",
            "receipt x1"
        ]
    );
}
