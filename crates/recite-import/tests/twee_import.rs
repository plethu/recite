#![cfg(test)]

use recite_core::diagnostic_contracts::import::INVALID;
use recite_import::{
    ImportFile, ImportRequest, ImportStatus, ImportedSource, SourceFamily, import,
};

#[test]
fn twee_import_refuses_multiple_story_data_files_even_with_distinct_passages() {
    let files = [
        ImportFile::new(
            "original.twee",
            "src/original.recite",
            ":: StoryTitle\nOriginal\n\n:: StoryData\n{\"start\":\"Start\"}\n\n:: Start\nHello.\n",
        ),
        ImportFile::new(
            "second.twee",
            "src/second.recite",
            ":: StoryTitle\nSecond\n\n:: StoryData\n{\"start\":\"Opening\"}\n\n:: Opening\nHi.\n",
        ),
    ];
    let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
    assert_eq!(report.status, ImportStatus::Invalid, "{report:#?}");
    assert_eq!(report.default_block, None);
    assert_eq!(report.files, [] as [ImportedSource; 0]);
    let [item] = &report.items[..] else {
        panic!("expected one diagnostic: {report:#?}");
    };
    assert_eq!(item.provenance.file, "second.twee");
    assert_eq!(&item.diagnostic.code, INVALID.code());
}

#[test]
fn twee_import_rejects_an_explicit_start_that_is_not_a_dialogue_passage() {
    for title in ["missing", "StoryTitle"] {
        let metadata =
            format!(":: StoryTitle\nOriginal\n\n:: StoryData\n{{\"start\":\"{title}\"}}\n");
        let files = [
            ImportFile::new("body.twee", "src/body.recite", ":: Start\nHello.\n"),
            ImportFile::new("story.twee", "src/story.recite", &metadata),
        ];
        let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
        assert_eq!(report.status, ImportStatus::Invalid, "{report:#?}");
        assert_eq!(report.default_block, None);
        let [item] = &report.items[..] else {
            panic!("expected one diagnostic: {report:#?}");
        };
        assert_eq!(item.provenance.file, "story.twee");
        assert_eq!(&item.diagnostic.code, INVALID.code());
        assert_eq!(item.provenance.record_key, "4");
        assert!(
            item.diagnostic
                .compatibility_message()
                .expect("detail")
                .contains(title)
        );
    }
}

#[test]
fn ambiguous_twee_start_never_depends_on_file_order() {
    for title in ["Dock", "Start"] {
        let metadata = format!(r#"{{"start":"{title}"}}"#);
        let story = format!(":: StoryData\n{metadata}\n:: Lobby\nWelcome.\n");
        let first = format!(":: {title}\nHello.\n");
        let second = format!(":: {title}\nGoodbye.\n");
        let mut files = [
            ImportFile::new("story.twee", "src/story.recite", &story),
            ImportFile::new("east.twee", "src/east.recite", &first),
            ImportFile::new("west.twee", "src/west.recite", &second),
        ];
        for _ in 0..files.len() {
            let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
            assert_eq!(report.status, ImportStatus::Invalid, "{report:#?}");
            assert!(report.default_block.is_none());
            assert_eq!(report.files, [] as [ImportedSource; 0]);
            let [item] = &report.items[..] else {
                panic!("expected one diagnostic: {report:#?}");
            };
            assert_eq!(&item.diagnostic.code, INVALID.code());
            let detail = item.diagnostic.compatibility_message().expect("detail");
            for name in [title, "east.twee", "west.twee"] {
                assert!(detail.contains(name), "{detail}");
            }
            files.rotate_left(1);
        }
    }
}

#[test]
fn twee_import_honors_an_explicit_start_across_files_and_defaults_when_omitted() {
    for (data, expected) in [
        (r#"{"start":"Opening Scene"}"#, "Opening_Scene"),
        (
            r#"{"creator":"Recite","start":"End of Scene"}"#,
            "End_of_Scene",
        ),
        ("{}", "Start"),
    ] {
        let metadata = format!(":: StoryTitle\nOriginal\n\n:: StoryData\n{data}\n");
        let files = [
            ImportFile::new("story.twee", "src/story.recite", &metadata),
            ImportFile::new(
                "body.twee",
                "src/body.recite",
                ":: Start\nHello.\n:: Opening Scene\n[[Go->Start]]\n:: End of Scene\n",
            ),
        ];
        let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
        assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
        assert_eq!(report.default_block.as_deref(), Some(expected));
    }
}

#[test]
fn malformed_or_repeated_story_data_never_defaults_to_start() {
    for (metadata, location) in [
        ("[null,null]", "1"),
        (r#"[null,null,"Wrong"]"#, "1"),
        (r#"{"start":42}"#, "1"),
        (r#"{"start":null}"#, "1"),
        (r#"{"start":"Missing",}"#, "1"),
        ("{}\n:: StoryData\n{}", "3"),
    ] {
        let source = format!(":: StoryData\n{metadata}\n:: Start\nHello.\n:: Wrong\nGoodbye.\n");
        let files = [ImportFile::new("story.twee", "src/story.recite", &source)];
        let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
        assert_eq!(report.status, ImportStatus::Invalid, "{metadata}");
        assert!(report.default_block.is_none());
        let [item] = &report.items[..] else {
            panic!("expected one diagnostic: {report:#?}");
        };
        assert_eq!(&item.diagnostic.code, INVALID.code());
        assert_eq!(item.provenance.record_key, location);
    }
}
