use super::{NameSuggestion, Names, suggest};

fn closest<'c>(name: &str, names: impl IntoIterator<Item = &'c str>) -> Option<&'c str> {
    suggest(name, names).map(|suggestion| match suggestion {
        NameSuggestion::Similar(name) | NameSuggestion::LooksTheSame(name) => name,
    })
}

#[test]
fn typos_find_their_name_and_distant_names_find_nothing() {
    let blocks = ["arrival", "arrival_return", "effects", "objects"];
    assert_eq!(closest("arrivl", blocks), Some("arrival"));
    assert_eq!(closest("effectz", blocks), Some("effects"));
    assert_eq!(closest("station", blocks), None);
    assert_eq!(
        closest("arrival", blocks),
        None,
        "an exact name is not a suggestion"
    );
}

#[test]
fn ties_resolve_by_name_order() {
    assert_eq!(closest("cat", ["cot", "cut", "bat"]), Some("bat"));
    assert_eq!(closest("cat", ["cut", "cot", "bat"]), Some("bat"));
}

#[test]
fn distance_counts_characters_not_bytes() {
    assert_eq!(closest("elise", ["élise"]), Some("élise"));
    assert_eq!(closest("abc", [""]), None);
    assert_eq!(closest("a", [""]), Some(""));
}

#[test]
fn length_alone_rules_out_distant_names() {
    let blocks = ["beat_0001", "beat_0002", "beat"];
    assert_eq!(closest("beat_", blocks), Some("beat"));
}

#[test]
fn search_matches_a_scan_of_every_candidate() {
    let names = (0..100)
        .flat_map(|n| {
            [
                format!("block_{n}"),
                format!("scene_{}", n * 7),
                format!("b{n}"),
            ]
        })
        .chain(["ä", "é", "xy", "yx", "xyz", "zxy"].map(String::from))
        .collect::<Vec<_>>();
    let index = Names::new(names.iter().map(String::as_str));
    let queries = (0..100)
        .flat_map(|n| {
            [
                format!("blocc_{n}"),
                format!("scene{n}"),
                format!("missing_{n}"),
            ]
        })
        .chain(["", "x", "y", "e", "xz", "xyw", "bloc"].map(String::from));
    for query in queries {
        let scanned = scan(&query, names.iter().map(String::as_str));
        assert_eq!(index.search(&query).0, scanned, "{query}");
    }
}

#[test]
fn distant_names_are_rejected_without_visiting_every_candidate() {
    let names = (0..10_000)
        .map(|n| format!("block_{n}"))
        .collect::<Vec<_>>();
    let index = Names::new(names.iter().map(String::as_str));
    let (found, visited) = index.search("missing_9999");
    assert_eq!(found, None);
    assert!(visited <= 8, "visited {visited} trie nodes");
    let (found, visited) = index.search("blocc_9999");
    assert_eq!(found, Some("block_9999"));
    assert!(visited <= 64, "visited {visited} trie nodes");
}

/// The definition the index must agree with: every candidate's full distance, then the smallest
/// within the bound, ties by name.
fn scan<'c>(name: &str, candidates: impl IntoIterator<Item = &'c str>) -> Option<&'c str> {
    let bound = (name.chars().count() / 3).max(1);
    candidates
        .into_iter()
        .filter(|candidate| *candidate != name)
        .map(|candidate| (levenshtein(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= bound)
        .min()
        .map(|(_, candidate)| candidate)
}

fn levenshtein(left: &str, right: &str) -> usize {
    let right = right.chars().collect::<Vec<_>>();
    let mut previous = (0..=right.len()).collect::<Vec<_>>();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right_char) in right.iter().enumerate() {
            current.push(
                (previous[column] + usize::from(left_char != *right_char))
                    .min(previous[column + 1] + 1)
                    .min(current[column] + 1),
            );
        }
        previous = current;
    }
    previous[right.len()]
}
