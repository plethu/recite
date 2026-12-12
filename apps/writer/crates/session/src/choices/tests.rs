use super::*;

#[test]
fn a_speaker_shows_its_id_beside_its_name_only_when_they_differ() {
    let options = speakers([
        ("Ivo Marsh".to_owned(), "ivo".to_owned()),
        ("lea".to_owned(), "lea".to_owned()),
    ]);
    let shown: Vec<_> = options
        .iter()
        .map(|option| {
            (
                option.title.as_str(),
                option.detail.as_str(),
                option.value.as_str(),
            )
        })
        .collect();
    assert_eq!(shown, [("Ivo Marsh", "ivo", "ivo"), ("lea", "", "lea")]);
}
