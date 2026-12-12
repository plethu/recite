//! Speakers by their schema display names, from one word to names longer than the margin.
use super::*;

/// A name with a word wider than the margin column at the narrowest window, and one that fits
/// the resting column but not beside the speaker control's chevron.
const LONG: &str = "Harbourmaster Ilse Marrow of the Lower Quay";
const MIDDLE: &str = "Mara Kessler";

/// A one-scene project whose schema gives its two speakers those names.
fn named() -> tempfile::TempDir {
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
        (
            "quay.recite",
            ":: quay default\n> speaker=mara @first\n  The tide's turned early.\n> speaker=ilse @second\n  Then the boats come in before the bell.\n> speaker=mara @third\n  And the ones still out past the light?\n> speaker=ilse @fourth\n  We wait for them. We always have.\n-> END\n",
        ),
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
            intent: "Names longer than the margin: each wraps between words against the gutter, breaks inside a word only when that word alone is too wide, and keeps its lines when its line is chosen.",
        },
        |record| {
            let directory = named();
            for (passage, caption) in [("fourth", "Long name chosen"), ("third", "Two-word name chosen")] {
                let mut stage = stage(App::with_writer(open(directory.path(), "quay.recite")), variant);
                stage.act(|app| {
                    if let Some(writer) = app.writer.as_mut() {
                        writer.change(|model| {
                            model.select(recite_writer_model::View::Passage(passage.into()))
                        });
                    }
                });
                // The chosen line's field holds the focus, as it does once a writer moves to it.
                stage.focus("Manuscript");
                stage.shot(record, caption);
            }
        },
    );
}
