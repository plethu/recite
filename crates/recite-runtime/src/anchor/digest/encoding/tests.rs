use super::{BUFFERED, Encoding};

#[test]
fn buffering_does_not_change_the_digest() {
    let lengths = [
        0,
        1,
        8,
        BUFFERED - 9,
        1,
        BUFFERED,
        BUFFERED + 1,
        3,
        BUFFERED * 5,
        BUFFERED - 1,
        2,
    ];
    let mut whole = Vec::new();
    let mut encoding = Encoding::default();
    for (piece, length) in (0_u8..).zip(lengths) {
        let bytes = vec![piece; length];
        encoding.update(&bytes);
        whole.extend(bytes);
    }
    assert_eq!(
        encoding.digest().as_bytes(),
        blake3::hash(&whole).as_bytes()
    );
}
