use bevy_ecs::message::Messages;
use recite_bevy::{
    ReciteAppExt, ReciteEffectMessage, ReciteEndingMessage, ReciteLineMessage, ReciteRequest,
    ReciteSession, ReciteSessionRequest,
};

use super::{Log, SHOP, app, chime, give, heard, load, write};

#[test]
fn acknowledgement_output_follows_entity_requests_and_effects_reach_handlers_once() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(give);
    let tram = load(
        &mut app,
        include_str!("../../../../fixtures/recite/valid/writer_examples/last_tram_linear.recite"),
    );
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle));
    app.update();
    assert_eq!(app.world().resource::<Log>().0, ["chime", "lamp x2"]);
    let effects: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<ReciteEffectMessage>>()
        .drain()
        .collect();
    assert_eq!(
        effects
            .iter()
            .map(|m| (
                m.session,
                m.sequence.get(),
                m.position.get(),
                m.effect.function.as_str()
            ))
            .collect::<Vec<_>>(),
        [(None, 0, 0, "chime"), (None, 0, 1, "give")]
    );
    let session = app.world_mut().spawn(ReciteSession::default()).id();
    write(
        &mut app,
        ReciteSessionRequest::new(session, ReciteRequest::start(tram)),
    );
    app.update();
    assert_eq!(heard(&mut app), ["All yours."]);
    let lines: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<ReciteLineMessage>>()
        .drain()
        .collect();
    let endings: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<ReciteEndingMessage>>()
        .drain()
        .collect();
    assert_eq!(
        lines
            .iter()
            .map(|m| (
                m.session,
                m.sequence.get(),
                m.position.get(),
                m.line.text.as_str()
            ))
            .collect::<Vec<_>>(),
        [
            (Some(session), 0, 0, "Is this the last tram?"),
            (Some(session), 0, 1, "Only if we get on it."),
            (Some(session), 0, 2, "Hold the door, then."),
            (None, 1, 0, "All yours."),
        ]
    );
    let [tram_ending, shop_ending] =
        <[_; 2]>::try_from(endings).expect("an ending for each session");
    assert_eq!(
        (
            tram_ending.session,
            tram_ending.sequence,
            tram_ending.position.get()
        ),
        (Some(session), lines[0].sequence, 3)
    );
    assert_eq!(
        (
            shop_ending.session,
            shop_ending.sequence,
            shop_ending.position.get()
        ),
        (None, lines[3].sequence, 1)
    );
    assert_eq!(shop_ending.deferred_effects.len(), 1);
    assert_eq!(shop_ending.deferred_effects[0].function, "give");
    assert_eq!(
        app.world_mut()
            .resource_mut::<Messages<ReciteEffectMessage>>()
            .drain()
            .count(),
        0
    );
    app.update();
    assert_eq!(
        app.world().resource::<Log>().0,
        ["chime", "lamp x2", "receipt x1"]
    );
}
