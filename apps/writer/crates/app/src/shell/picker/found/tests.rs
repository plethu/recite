use super::*;

fn speaker(name: &str, detail: &str) -> Entry {
    Entry {
        item: Item::Speaker(name.into()),
        title: name.into(),
        found: None,
        detail: detail.into(),
    }
}

#[test]
fn a_speaker_row_says_the_id_it_shows() {
    assert_eq!(speaker("Ivo Marsh", "ivo").spoken(None), "Ivo Marsh, ivo");
    assert_eq!(speaker("Mara", "").spoken(None), "Mara");
}
