use super::*;

fn speaker(name: &str, id: &str) -> Entry {
    Entry {
        item: Item::Speaker(id.into()),
        title: name.into(),
        found: None,
        detail: if name == id { String::new() } else { id.into() },
    }
}

#[test]
fn a_speaker_row_says_its_id_unless_its_name_already_does() {
    assert_eq!(speaker("Ivo Marsh", "ivo").spoken(None), "Ivo Marsh, ivo");
    // A name that differs from its id only in case is heard once.
    assert_eq!(speaker("Mara", "mara").spoken(None), "Mara");
    assert_eq!(speaker("lea", "lea").spoken(None), "lea");
}
