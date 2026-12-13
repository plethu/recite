use super::*;

#[test]
fn a_speaker_shows_its_id_beside_a_display_name_that_differs_by_more_than_case() {
    let report = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        r#"{"schema_version":1,"speakers":{"ivo":{"display_name":"Ivo Marsh"},"mara":{"display_name":"Mara"},"lea":{}}}"#,
    );
    let names = SpeakerNames::new(report.schema.as_ref());
    let options = speakers(
        ["ivo", "mara", "lea", "stranger"].map(str::to_owned).into(),
        &names,
    );
    let shown: Vec<_> = options
        .iter()
        .map(|option| (option.title.as_str(), option.detail.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("Ivo Marsh", "ivo"),
            ("Mara", ""),
            ("lea", ""),
            ("stranger", "")
        ]
    );
}
