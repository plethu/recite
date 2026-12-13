use crate::query;
use recite_compiler::authoring::SavedDocument;
use recite_core::DocumentKey;
use recite_writer_model::{SearchIndex, SearchQuery, SpeakerMatch, SpeakerNames, passage_excerpt};

#[test]
fn saved_hits_identify_distinct_passages_and_retain_their_snapshot()
-> Result<(), Box<dyn std::error::Error>> {
    let key = DocumentKey::new("scene.recite")?;
    let source = ":: start default\n> @ffee6p8\n  Courier waits.\n> @rthh7ab\n  Courier leaves.\n? @bqyvpqq\n  Courier?\n  -> END\n";
    let mut index = SearchIndex::build(&[SavedDocument::new(key.clone(), source)]);
    let results = index.search_results(&query("courier"), 10);
    let ids = (0..results.len())
        .map(|n| {
            results
                .get(n)
                .and_then(|hit| hit.passage.as_ref())
                .map(|id| id.as_str())
        })
        .collect::<Vec<_>>();
    assert_eq!(ids, [Some("ffee6p8"), Some("rthh7ab"), Some("bqyvpqq")]);
    index.replace_document(&SavedDocument::new(
        key,
        source.replace("Courier", "Zeppelin"),
    ));
    assert_eq!(index.search_results(&query("courier"), 10).total(), 0);
    assert_eq!(
        results
            .get(1)
            .ok_or("second hit")?
            .passage
            .as_ref()
            .map(|id| id.as_str()),
        Some("rthh7ab")
    );
    Ok(())
}

#[test]
fn unfrozen_passages_remain_searchable_without_inventing_navigation_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let index = SearchIndex::build(&[SavedDocument::new(
        DocumentKey::new("scene.recite")?,
        ":: start\n> draft@\n  Courier.\n",
    )]);
    let results = index.search_results(&query("courier"), 10);
    assert_eq!(results.total(), 1);
    assert!(results.get(0).ok_or("draft hit")?.passage.is_none());
    Ok(())
}

#[test]
fn snippets_show_late_unicode_matches_with_bounded_output() -> Result<(), Box<dyn std::error::Error>>
{
    let text = format!(
        "{}CAFÉ_東京 arrives with the courier. {}",
        "A quiet hallway. ".repeat(500),
        "🦊 ".repeat(500)
    );
    let source = format!(":: start default\n> @ffee6p8\n  {text}\n-> END\n");
    let index = SearchIndex::build(&[SavedDocument::new(
        DocumentKey::new("scene.recite")?,
        source,
    )]);
    let results = index.search_results(&query("café_東京"), 1);
    let hit = results.get(0).ok_or("Unicode hit")?;
    for limit in [40, 90, 120] {
        let excerpt = hit.excerpt(&query("café_東京"), limit);
        assert!(excerpt.contains("CAFÉ_東京"), "{excerpt}");
        assert!(excerpt.starts_with("… "));
        assert!(excerpt.ends_with('…'));
        assert!(excerpt.chars().count() <= limit);
    }
    assert!(
        hit.excerpt(&query("scene"), 90)
            .starts_with("A quiet hallway.")
    );
    assert_eq!(hit.excerpt(&query("café_東京"), 0), "");
    assert_eq!(hit.excerpt(&query("café_東京"), 2), "A ");
    Ok(())
}

fn named(speakers: &str) -> Result<SpeakerNames, String> {
    let report = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        &format!(r#"{{"schema_version":1,"speakers":{{{speakers}}}}}"#),
    );
    Ok(SpeakerNames::new(Some(&report.schema.ok_or("schema")?)))
}

const HARBOUR: &str = ":: start default\n> speaker=ivo @ffee6p8\n  The tide is out.\n> speaker=lea @rthh7ab\n  The tide is in.\n> speaker=ivo @bqyvpqq\n  Marsh water rises.\n-> END\n";

fn found(index: &SearchIndex, query: &SearchQuery) -> Vec<String> {
    let results = index.search_results(query, 10);
    assert_eq!(results.total(), results.len());
    (0..results.len())
        .filter_map(|position| {
            results
                .get(position)?
                .passage
                .as_ref()
                .map(ToString::to_string)
        })
        .collect()
}

#[test]
fn a_word_of_a_speaker_s_display_name_finds_their_lines_and_only_theirs()
-> Result<(), Box<dyn std::error::Error>> {
    let index = SearchIndex::build(&[SavedDocument::new(
        DocumentKey::new("scene.recite")?,
        HARBOUR,
    )]);
    let names = named(r#""ivo":{"display_name":"Ivo Marsh"},"lea":{"display_name":"Léa"}"#)?;
    let named = |text| SearchQuery::new(text, &names);
    assert_eq!(found(&index, &named("marsh")), ["ffee6p8", "bqyvpqq"]);
    assert_eq!(found(&index, &named("LÉA")), ["rthh7ab"]);
    assert_eq!(found(&index, &named("tide marsh")), ["ffee6p8"]);
    assert_eq!(found(&index, &named("marsh léa")), Vec::<String>::new());
    // The id still finds a speaker's lines, and without names only the words do.
    assert_eq!(found(&index, &named("lea")), ["rthh7ab"]);
    assert_eq!(found(&index, &query("marsh")), ["bqyvpqq"]);
    Ok(())
}

#[test]
fn a_hit_says_which_forms_of_its_speaker_matched() -> Result<(), Box<dyn std::error::Error>> {
    let index = SearchIndex::build(&[SavedDocument::new(
        DocumentKey::new("scene.recite")?,
        HARBOUR,
    )]);
    let names = named(r#""ivo":{"display_name":"Ivo Marsh"},"lea":{"display_name":"Léa"}"#)?;
    let matched = |text, position| -> Result<SpeakerMatch, String> {
        let query = SearchQuery::new(text, &names);
        let results = index.search_results(&query, 10);
        Ok(query.speaker_match(results.get(position).ok_or("hit")?))
    };
    assert_eq!(
        matched("marsh", 0)?,
        SpeakerMatch {
            id: false,
            name: true
        }
    );
    assert_eq!(
        matched("IVO", 0)?,
        SpeakerMatch {
            id: true,
            name: true
        }
    );
    assert_eq!(
        matched("lea", 0)?,
        SpeakerMatch {
            id: true,
            name: false
        }
    );
    assert_eq!(matched("tide", 0)?, SpeakerMatch::default());
    Ok(())
}

#[test]
fn a_query_marks_its_words_whole() {
    assert_eq!(query("marsh ivo tide").marks("Ivo Marsh"), [0..3, 4..9]);
    assert_eq!(query("mar").marks("Mara Marsh"), []);
}

#[test]
fn passage_excerpts_use_substrings_and_keep_original_unicode() {
    let text = format!(
        "{}İstanbul's Courier’s packet arrives. {}",
        "A quiet hallway. ".repeat(500),
        "A quiet ending. ".repeat(50)
    );
    for (query, expected) in [
        ("cour", "Courier’s"),
        ("cour pack", "Courier’s"),
        ("courier’s", "Courier’s"),
        ("İST", "İstanbul's"),
        ("packet", "packet"),
    ] {
        let excerpt = passage_excerpt(&text, query, 90);
        assert!(excerpt.contains(expected), "{query}: {excerpt}");
        assert!(excerpt.starts_with("… "));
        assert!(excerpt.chars().count() <= 90);
    }
    let token = format!("{}İCourier’spacket", "x".repeat(20_000));
    let excerpt = passage_excerpt(&token, "cour", 90);
    assert!(excerpt.contains("İCourier’spacket"));
    assert!(excerpt.chars().count() <= 90);
}
