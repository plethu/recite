use super::*;

#[test]
fn turning_pages_stops_at_the_first_and_is_held_within_the_last() {
    assert_eq!(PageIndex::FIRST.previous(), PageIndex::FIRST);
    assert_eq!(PageIndex::new(2).previous(), PageIndex::new(1));
    assert_eq!(PageIndex::new(2).next().within(3), PageIndex::new(2));
    assert_eq!(PageIndex::new(4).within(0), PageIndex::FIRST);
    assert!(PageIndex::FIRST.is_first() && !PageIndex::new(1).is_first());
    assert!(!PageIndex::new(1).is_last_of(3) && PageIndex::new(2).is_last_of(3));
    assert!(PageIndex::FIRST.is_last_of(0));
}

#[test]
fn a_page_shows_its_own_items_and_counts_from_one() {
    assert_eq!(PageIndex::holding(7, 8), PageIndex::FIRST);
    assert_eq!(PageIndex::holding(8, 8), PageIndex::new(1));
    assert_eq!(PageIndex::new(1).items(8, 20), 8..16);
    assert_eq!(PageIndex::new(2).items(8, 20), 16..20);
    assert_eq!(PageIndex::new(2).number(), 3);
}
