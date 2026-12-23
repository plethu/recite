use std::fs;

use super::{decode_text, keep_byte_order_mark, read_text};

const MARKED: &[u8] = b"\xef\xbb\xbf:: start\n";

#[test]
fn reading_leaves_out_one_leading_mark() {
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("a.recite");
    fs::write(&path, MARKED).expect("marked file");
    assert_eq!(read_text(&path).expect("text"), ":: start\n");
    assert_eq!(decode_text(MARKED.to_vec()).expect("text"), ":: start\n");
    assert_eq!(
        decode_text("a\u{feff}b".into()).expect("text"),
        "a\u{feff}b"
    );
}

#[test]
fn replacing_a_file_keeps_its_mark() {
    let temp = tempfile::tempdir().expect("tempdir");
    let marked = temp.path().join("marked.recite");
    let plain = temp.path().join("plain.recite");
    fs::write(&marked, MARKED).expect("marked file");
    fs::write(&plain, ":").expect("plain file");
    let text = b":: end\n";
    let kept = keep_byte_order_mark(&marked, text).expect("contents");
    assert_eq!(&*kept, b"\xef\xbb\xbf:: end\n");
    assert_eq!(
        &*keep_byte_order_mark(&marked, &kept).expect("contents"),
        &*kept
    );
    for unmarked in [plain, temp.path().join("new.recite")] {
        assert_eq!(
            &*keep_byte_order_mark(&unmarked, text).expect("contents"),
            text
        );
    }
}
