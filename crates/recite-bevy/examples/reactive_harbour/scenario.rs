#[path = "game.rs"]
mod game;
#[path = "host.rs"]
mod host;
#[path = "project.rs"]
mod project;
#[path = "screen.rs"]
mod screen;

use std::path::Path;

use recite_bevy::scrollback::AuthoredText;

use game::{Game, Queries};
use host::Harbour;

pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn run(root: &Path) -> Result<()> {
    let mut harbour = Harbour::new(root)?;
    harbour.start(None)?;
    assert_eq!(harbour.history.forward(None, 64)?.count(), 0);
    let (line, slot, first) = harbour.show_next()?.ok_or("opening line")?;
    assert_eq!(line.id, "gate_greeting");
    assert!(harbour.confirm(&line, slot).is_err());
    assert_eq!(harbour.history.forward(None, 64)?.count(), 1);
    let opening = harbour.save()?;
    harbour.restore(opening)?;
    let (next, _, _) = harbour.show_next()?.ok_or("saved second line")?;
    assert_eq!(next.id, "fresh_rope");
    harbour.show_to_prompt()?;
    let shown_prompt = harbour.save()?;
    harbour.restore(shown_prompt)?;

    // Resolve the check before saving, then change the skill to prove the
    // replay reuses the saved failure even if a new attempt would pass.
    let knot = harbour.choose("try_knot")?.ok_or("accepted knot")?;
    assert_eq!(harbour.app.world().resource::<Game>().knot_attempts, 1);
    harbour
        .app
        .world_mut()
        .resource_mut::<Game>()
        .improve_seamanship();
    let blocked = harbour.save()?;
    harbour.restore(blocked)?;
    assert_eq!(
        harbour
            .history
            .previous_decision(None)?
            .ok_or("missing restored knot response")?
            .occurrence(),
        knot
    );
    assert_eq!(harbour.app.world().resource::<Game>().knot_attempts, 1);
    harbour.acknowledge()?;
    harbour.show_to_prompt()?;

    harbour.choose("ask_seal")?.ok_or("accepted seal")?;
    assert!(harbour.app.world().resource::<Game>().seal_remembered());
    let topic = harbour.save()?;
    harbour.restore(topic)?;
    assert_eq!(harbour.app.world().resource::<Game>().topic_writes, 1);
    harbour.acknowledge()?;
    harbour.show_to_prompt()?;
    assert_eq!(harbour.row_available("ask_seal"), Some(false));
    assert!(harbour.choose("ask_seal")?.is_none());
    for _ in 0..2 {
        harbour
            .choose("ask_tide")?
            .ok_or("accepted tide question")?;
        harbour.show_to_prompt()?;
    }
    harbour.choose("leave_gate")?.ok_or("accepted departure")?;
    harbour.show_to_prompt()?;
    assert!(harbour.ended());

    harbour.end()?;
    harbour
        .app
        .world_mut()
        .resource_mut::<Game>()
        .return_to_gate();
    harbour.start(Some("fr"))?;
    harbour.show_to_prompt()?;
    assert_eq!(harbour.row_available("ask_seal"), Some(false));
    assert!(harbour.choose("ask_seal")?.is_none());
    let departure = harbour
        .choose("leave_gate")?
        .ok_or("accepted French departure")?;
    harbour.show_to_prompt()?;
    assert!(harbour.ended());

    let history = &harbour.history;
    let entries = history.forward(None, 64)?.collect::<Vec<_>>();
    let ids = entries
        .iter()
        .map(|entry| match entry.authored() {
            AuthoredText::Line { id, .. } => id.as_str(),
            AuthoredText::Choice { id, .. } => id.as_str(),
            _ => panic!("unexpected history entry"),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        [
            "gate_greeting",
            "fresh_rope",
            "ives_interjection",
            "lantern_search",
            "seal_notice",
            "gate_questions",
            "try_knot",
            "knot_failed",
            "gate_questions",
            "ask_seal",
            "seal_answer",
            "gate_questions",
            "ask_tide",
            "tide_answer",
            "gate_questions",
            "ask_tide",
            "tide_answer",
            "gate_questions",
            "leave_gate",
            "gate_greeting",
            "lantern_returned",
            "gate_questions",
            "leave_gate",
        ]
    );
    assert_ne!(entries[13].occurrence(), entries[16].occurrence());
    assert_ne!(entries[5].occurrence(), entries[8].occurrence());
    let original = history.get(first)?.displayed();
    assert_eq!(original.locale, None);
    assert_eq!(original.speaker.as_deref(), Some("Gatekeeper"));
    let translated = entries[19].displayed();
    assert_eq!(
        translated.text,
        "Attention à la marche. La mer a emporté la dernière."
    );
    assert_eq!(translated.speaker.as_deref(), Some("Gardienne"));
    assert_eq!(
        translated
            .locale
            .as_ref()
            .map(recite_core::LocaleId::as_str),
        Some("fr")
    );
    assert_eq!(
        history.get(departure)?.displayed().text,
        "Je ferais mieux d’y aller."
    );

    // Browsing only the saved text also works when there is no active conversation.
    let last_tide = entries[16].occurrence();
    harbour.end()?;
    let counts = activity(&harbour);
    let history = &harbour.history;
    let previous = history
        .previous_decision(Some(departure))?
        .ok_or("previous decision")?;
    assert_eq!(previous.displayed().text, "I'd better go.");
    let page = history
        .backward(Some(previous.occurrence()), 3)?
        .collect::<Vec<_>>();
    assert_eq!(page.len(), 3);
    assert_eq!(page[1].occurrence(), last_tide);
    println!("From scrollback: {}", previous.displayed().text);
    assert_eq!(activity(&harbour), counts);
    Ok(())
}

fn activity(harbour: &Harbour) -> (usize, usize, usize) {
    let world = harbour.app.world();
    let game = world.resource::<Game>();
    (
        world.resource::<Queries>().count(),
        game.knot_attempts,
        game.topic_writes,
    )
}
