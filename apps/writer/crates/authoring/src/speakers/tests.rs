use super::SpeakerNames;
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};

fn schema(speakers: &str) -> ProjectSchema {
    let report = load_schema_manifest_str(
        "schema.json",
        &format!(r#"{{"schema_version":1,"speakers":{{{speakers}}}}}"#),
    );
    assert_eq!(report.diagnostics, []);
    report.schema.expect("schema")
}

#[test]
fn a_shared_name_carries_each_speaker_s_id() {
    let names = SpeakerNames::new(Some(&schema(
        r#""guard_a":{"display_name":"Guard"},"guard_b":{"display_name":"guard"},"ivo":{"display_name":"Ivo Marsh"}"#,
    )));
    assert_eq!(names.name("guard_a"), "Guard (guard_a)");
    assert_eq!(names.name("guard_b"), "guard (guard_b)");
    assert_eq!(names.name("ivo"), "Ivo Marsh");
    assert_eq!(names.display_name("guard_a"), "Guard");
}

#[test]
fn names_that_differ_only_in_normalisation_read_the_same() {
    let names = SpeakerNames::new(Some(&schema(
        "\"lea\":{\"display_name\":\"L\u{e9}a\"},\"leah\":{\"display_name\":\"Le\u{301}a\"}",
    )));
    assert_eq!(names.name("lea"), "L\u{e9}a (lea)");
    assert_eq!(names.name("leah"), "Le\u{301}a (leah)");
}

#[test]
fn a_speaker_shown_by_its_id_keeps_it_bare_when_another_reads_the_same() {
    let names = SpeakerNames::new(Some(&schema(
        r#""ivo":{},"stranger":{"display_name":"Ivo"}"#,
    )));
    assert_eq!(names.name("ivo"), "ivo");
    assert_eq!(names.name("stranger"), "Ivo (stranger)");
}

#[test]
fn undeclared_speakers_and_projects_without_a_schema_show_ids() {
    let names = SpeakerNames::new(Some(&schema(r#""ivo":{"display_name":"Ivo Marsh"}"#)));
    assert_eq!(names.name("stranger"), "stranger");
    assert_eq!(names.display_name("stranger"), "stranger");
    assert_eq!(SpeakerNames::new(None).name("ivo"), "ivo");
}

#[test]
fn the_id_shows_beside_a_display_name_that_differs_by_more_than_case() {
    let names = SpeakerNames::new(Some(&schema(
        r#""mara":{"display_name":"Mara"},"ivo":{"display_name":"Ivo Marsh"},"quill":{}"#,
    )));
    assert!(!names.shows_id("mara"));
    assert!(names.shows_id("ivo"));
    assert!(!names.shows_id("quill"));
}

#[test]
fn speakers_are_ordered_by_the_names_shown() {
    let names = SpeakerNames::new(Some(&schema(
        r#""zed":{"display_name":"Anna"},"amos":{"display_name":"Zoe"},"bell":{},"ivo":{"display_name":"anna"}"#,
    )));
    assert_eq!(names.ordered(), ["ivo", "zed", "bell", "amos"]);
}
