use super::*;

fn names(files: &[&[&str]]) -> Vec<Vec<String>> {
    let defined = files
        .iter()
        .map(|names| names.iter().map(|name| (*name).to_owned()).collect())
        .collect::<Vec<Vec<String>>>();
    let (names, _) = name_files(&defined);
    names
        .iter()
        .zip(&defined)
        .map(|(table, originals)| originals.iter().map(|name| table[name].clone()).collect())
        .collect()
}

#[test]
fn valid_names_are_kept_and_others_take_the_nearest_free_name() {
    assert_eq!(
        names(&[
            &["The Cellar", "Élodie's Room", "1st", "END"],
            &["The_Cellar", "Start"],
            &["Start"],
        ]),
        [
            vec!["The_Cellar_2", "Élodie_s_Room", "_1st", "END_2"],
            vec!["The_Cellar", "Start"],
            vec!["Start_2"],
        ]
    );
}

#[test]
fn a_new_name_is_one_recite_accepts() {
    assert_eq!(
        names(&[&["Ｃａｆｅ\u{301} (2)", "🦊", "\u{301}a", "-x"]]),
        [["Café__2_", "_", "_\u{301}a", "_-x"]]
    );
}

#[test]
fn a_jump_reaches_a_block_in_one_other_file_by_its_path() {
    let files = [
        ImportFile::new("north.twee", "src/north.recite", ""),
        ImportFile::new("south.twee", "src/south.recite", ""),
        ImportFile::new("east.twee", "src/east.recite", ""),
    ];
    let defined = [
        vec!["Start".to_owned()],
        vec!["The Docks".to_owned(), "Shared".to_owned()],
        vec!["Shared".to_owned()],
    ];
    let table = BlockNames::new(&files, &defined);
    assert_eq!(
        table.target(FileIndex::new(0), "Start").ok().as_deref(),
        Some("Start")
    );
    assert_eq!(
        table.target(FileIndex::new(0), "The Docks").ok().as_deref(),
        Some("src/south.recite::The_Docks")
    );
    assert_eq!(
        table.target(FileIndex::new(1), "Shared").ok().as_deref(),
        Some("Shared"),
        "a file's own block wins over another file's"
    );
    assert_eq!(
        table.target(FileIndex::new(0), "Missing").ok().as_deref(),
        Some("Missing")
    );
    let ambiguous = table
        .target(FileIndex::new(0), "Shared")
        .expect_err("two files define it");
    assert_eq!(ambiguous.paths, ["src/south.recite", "src/east.recite"]);
}
