//! Speakers by their schema display names, from one word to names longer than the margin.
use super::*;

/// A name with a word wider than the margin column at the narrowest window, and one that fits
/// the resting column but not beside the speaker control's chevron.
const LONG: &str = "Harbourmaster Ilse Marrow of the Lower Quay";
const MIDDLE: &str = "Mara Kessler";

/// A French catalogue for that scene: one line translated, the rest waiting.
const FRENCH: &str = "msgid \"\"\nmsgstr \"Language: fr\\n\"\n\n#. file: quay.recite\n#. block: quay\n#. speaker: mara\nmsgctxt \"first\"\nmsgid \"The tide's turned early.\"\nmsgstr \"La marée a tourné tôt.\"\n\n#. file: quay.recite\n#. block: quay\n#. speaker: ilse\nmsgctxt \"second\"\nmsgid \"Then the boats come in before the bell.\"\nmsgstr \"\"\n";

/// The quay's lines, the long-named speaker answering the other.
const QUAY: &str = ":: quay default\n> speaker=mara @first\n  The tide's turned early.\n> speaker=ilse @second\n  Then the boats come in before the bell.\n> speaker=mara @third\n  And the ones still out past the light?\n> speaker=ilse @fourth\n  We wait for them. We always have.\n-> END\n";

/// The quay as two beats, the first opened by the long-named speaker, so the card the map opens
/// on carries the name at every scale.
const QUAY_BEATS: &str = ":: quay default\n> speaker=ilse @first\n  Then the boats come in before the bell.\n-> bell\n\n:: bell\n> speaker=mara @second\n  And the ones still out past the light?\n-> END\n";

/// A one-scene project of `source` whose schema gives its two speakers those names, with a
/// French catalogue.
fn named(source: &str) -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("speaker names project folder");
    let schema = format!(
        r#"{{"schema_version":1,"speakers":{{"ilse":{{"display_name":"{LONG}"}},"mara":{{"display_name":"{MIDDLE}"}}}}}}"#
    );
    let files = [
        (
            "recite.project.toml",
            "format_version = 1\n[project]\ncontent_set = \"quay\"\nversion = \"1\"\nschema = \"schema.json\"\n",
        ),
        ("schema.json", schema.as_str()),
        ("fr.po", FRENCH),
        ("quay.recite", source),
    ];
    for (name, contents) in files {
        fs::write(directory.path().join(name), contents).expect("speaker names project file");
    }
    directory
}

pub(in crate::tests::gallery) fn speakers(record: &mut Recorder, variant: Variant) {
    record.scene(
        &Meta {
            id: "script.speaker-names",
            group: "Script",
            title: "Script, speakers by their schema names",
            intent: "Speakers whose schema gives display names, one of two words: the margin labels carry the names while the script keeps the ids.",
        },
        |record| {
            let directory = sample();
            stage(
                App::with_writer(open(directory.path(), "floodgate_waterfall.recite")),
                variant,
            )
            .shot(record, "Floodgate alarm beat");
        },
    );
    record.scene(
        &Meta {
            id: "script.speaker-names-long",
            group: "Script",
            title: "Script, long speaker names",
            intent: "Names longer than the margin: each wraps between words against the gutter, breaks inside a word only when that word alone is too wide, and keeps its lines when its line is chosen. The chosen line's speaker control grows with the name, shown at rest, hovered, pressed and with keyboard focus, and its id never runs into the next speaker.",
        },
        |record| {
            let directory = named(QUAY);
            // The two chosen lines first, then the long name's control in each state, each from
            // a fresh stage.
            for (passage, name, caption) in [
                ("fourth", LONG, Some("Long name chosen")),
                ("third", MIDDLE, Some("Two-word name chosen")),
                ("fourth", LONG, None),
            ] {
                let mut stage = stage(App::with_writer(open(directory.path(), "quay.recite")), variant);
                stage.act(|app| {
                    if let Some(writer) = app.writer.as_mut() {
                        writer.change(|model| {
                            model.select(recite_writer_model::View::Passage(passage.into()))
                        });
                    }
                });
                // The chosen line's field holds the focus, as it does once a writer moves to it,
                // and the line, down to the id under its speaker, is in view at every scale.
                stage.focus("Manuscript");
                stage.scroll_into_view(&format!("@{passage}"));
                if let Some(caption) = caption {
                    stage.shot(record, caption);
                    continue;
                }
                let control = format!("Change speaker, {name}…");
                stage.hover(&control);
                stage.shot(record, "Speaker control hovered");
                stage.press(&control);
                stage.shot(record, "Speaker control pressed");
                // Released away from the control, so the press doesn't open the speaker slip.
                stage.park_pointer();
                stage.release();
                stage.focus("Manuscript");
                stage.tab(true);
                stage.shot(record, "Speaker control with keyboard focus");
            }
        },
    );
    record.scene(
        &Meta {
            id: "map.speaker-names-long",
            group: "Map",
            title: "Map, long speaker names",
            intent: "A beat opened by a speaker with a long schema name: the card's voice line stays inside the card, cut with an ellipsis where the name cannot fit, while the card's own name reads it whole.",
        },
        |record| {
            let directory = named(QUAY_BEATS);
            let mut stage = stage(App::with_writer(open(directory.path(), "quay.recite")), variant);
            command(&mut stage, WriterCommand::Map);
            stage.shot(record, "Quay map");
        },
    );
    record.scene(
        &Meta {
            id: "localise.speaker-names-long",
            group: "Workspaces",
            title: "Localise, long speaker names",
            intent: "Lines whose speakers have long schema names, in a catalogue: each source line's caption carries the speaker's name without crowding the line or its translation.",
        },
        |record| {
            let directory = named(QUAY);
            let mut stage = stage(App::with_writer(open(directory.path(), "quay.recite")), variant);
            let mut location = located(Screen::Localise, "quay.recite");
            location.catalogue = Some("fr.po".into());
            visit(&mut stage, &location);
            // A caption with the long name, in view at every scale.
            stage.scroll_into_view(LONG);
            stage.shot(record, "Quay in French");
        },
    );
    record.scene(
        &Meta {
            id: "overlay.find-speaker-names",
            group: "Overlays",
            title: "Find, by a speaker's name or id",
            intent: "Find matches what Writer shows: a word of a speaker's display name finds their lines with the name marked, and an id the name doesn't show is set after it, marked.",
        },
        |record| {
            let directory = sample();
            let mut stage = stage(
                App::with_writer(open(directory.path(), "floodgate_waterfall.recite")),
                variant,
            );
            stage.act(|app| app.open_picker(Search::ProjectText));
            stage.act(|app| app.filter_picker("marsh".into()));
            stage.shot(record, "A word of the name");
            stage.act(|app| app.filter_picker("lea".into()));
            stage.shot(record, "An id the name doesn't show");
        },
    );
    record.scene(
        &Meta {
            id: "script.speaker-slip-names",
            group: "Script",
            title: "Speaker slip, shared names and long ids",
            intent: "The slip lists declared speakers by display name in name order, then speakers the scene uses that the schema doesn't declare, each with its id beside it: two speakers sharing a name are told apart by their ids, and a long id keeps its width up to half the row before it is shortened.",
        },
        |record| {
            let directory = shared_names();
            let mut stage = stage(App::with_writer(open(directory.path(), "post.recite")), variant);
            stage.act(|app| {
                if let Some(writer) = app.writer.as_mut() {
                    writer.change(|model| {
                        model.select(recite_writer_model::View::Passage("first".into()))
                    });
                }
            });
            let control = "Change speaker, Guard (guard_a)…";
            let corner = stage.corner(control);
            stage.activate(control);
            stage.act(|app| {
                if let Some(picker) = &mut app.picker {
                    picker.placement = corner;
                }
            });
            stage.shot(record, "Speaker slip");
        },
    );
    record.scene(
        &Meta {
            id: "preview.speaker-names-long",
            group: "Preview",
            title: "Preview, long speaker names",
            intent: "A run whose speakers have long schema names: each name wraps between words within the margin column, and inside a word only when that word alone is too wide.",
        },
        |record| {
            let directory = named(QUAY);
            let mut stage = stage(App::with_writer(open(directory.path(), "quay.recite")), variant);
            command(&mut stage, WriterCommand::Preview);
            stage.activate("Continue preview");
            stage.shot(record, "Quay previewed");
        },
    );
}

/// A post whose two guards share a display name, beside a relief whose id is longer than the
/// speaker slip's id column and an abbot the schema doesn't declare.
fn shared_names() -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("shared names project folder");
    let files = [
        (
            "recite.project.toml",
            "format_version = 1\n[project]\ncontent_set = \"post\"\nversion = \"1\"\nschema = \"schema.json\"\n",
        ),
        (
            "schema.json",
            r#"{"schema_version":1,"speakers":{"guard_a":{"display_name":"Guard"},"guard_b":{"display_name":"Guard"},"npc_harbourmaster_second_shift_relief":{"display_name":"Ilse Marrow"},"warden":{}}}"#,
        ),
        (
            "post.recite",
            ":: post default\n> speaker=guard_a @first\n  Halt.\n> speaker=guard_b @second\n  Who goes there?\n> speaker=abbot @third\n  Only an old man.\n-> END\n",
        ),
    ];
    for (name, contents) in files {
        fs::write(directory.path().join(name), contents).expect("shared names project file");
    }
    directory
}
