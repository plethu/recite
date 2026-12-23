use std::path::Path;

use crate::po::PoDocument;

#[test]
fn bare_relative_paths_use_current_directory_as_parent() {
    assert_eq!(
        super::normalized_parent(Path::new("catalog.po")),
        Path::new(".")
    );
}

#[test]
fn a_catalogue_keeps_its_byte_order_mark() {
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("fr.po");
    let text = "msgctxt \"greeting\"\nmsgid \"Hello.\"\nmsgstr \"Bonjour.\"\n";
    std::fs::write(&path, format!("\u{feff}{text}")).expect("catalogue");
    let read = PoDocument::read(&path).expect("marked catalogue");
    assert_eq!(read.source(), text);
    let edited = PoDocument::parse(text.replace("Bonjour", "Salut")).expect("edited catalogue");
    edited
        .write_atomically(&path, &read.fingerprint())
        .expect("write");
    assert_eq!(
        std::fs::read_to_string(&path).expect("catalogue"),
        format!("\u{feff}{}", edited.source())
    );
}
