use super::Lookalikes;

#[test]
fn a_name_finds_the_one_it_looks_like() {
    for (written, known) in [
        ("k\u{435}y", "key"),
        ("key", "k\u{435}y"),
        ("sh\u{200b}op", "shop"),
        ("cafe\u{301}", "café"),
        ("\u{30ed}", "\u{53e3}"),
        ("عل\u{64a}", "عل\u{6cc}"),
    ] {
        assert_eq!(Lookalikes::new([known, "other"]).find(written), Some(known));
    }
}

#[test]
fn names_a_reader_can_tell_apart_are_not_lookalikes() {
    for (written, known) in [
        ("cle", "clé"),
        ("は", "ば"),
        ("barn", "bam"),
        ("key", "key"),
    ] {
        assert_eq!(Lookalikes::new([known]).find(written), None, "{written}");
    }
}
