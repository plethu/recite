use super::*;
use recite_writer_session::localisation::context_data::NearbyLine;

#[test]
fn an_update_names_its_speakers_as_the_script_does() {
    let report = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        r#"{"schema_version":1,"speakers":{"ivo":{"display_name":"Ivo Marsh"},"lea":{"display_name":"Léa"}}}"#,
    );
    let speakers = SpeakerNames::new(report.schema.as_ref());
    let change = Change {
        kind: Kind::Added,
        context: "alarm_line".into(),
        old: None,
        new: Some("The lower gate is stuck open.".into()),
        translation: String::new(),
        file: "floodgate.recite".into(),
        beat: "alarm".into(),
        speaker: Some("ivo".into()),
        nearby: vec![NearbyLine {
            speaker: Some("lea".into()),
            text: "Then we run.".into(),
        }],
        notes: Vec::new(),
        destination: None,
    };
    let update = update(&change, &speakers);
    assert_eq!(update.beat, "alarm · Ivo Marsh");
    assert_eq!(
        update.source.caption,
        "New · floodgate.recite · alarm · Ivo Marsh"
    );
    assert_eq!(
        update.detail.as_deref(),
        Some("Nearby source\nLéa\nThen we run.")
    );
}
