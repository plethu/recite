//! A block rename follows the block into the manifest and the fixtures.

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, BlockFile, BlockFileKind, BlockFileRefusal,
    CancellationToken, SavedDocument, SnapshotGeneration,
};
use recite_core::{DocumentKey, SourcePosition};

fn rename(
    documents: &[(&str, &str)],
    to: &str,
    files: &[(BlockFileKind, &str)],
) -> Result<Vec<(usize, String)>, BlockFileRefusal<usize>> {
    let key = |name: &str| DocumentKey::new(name).expect("document key");
    let mut kernel = AuthoringKernel::with_unavailable_schema();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::default(),
            documents
                .iter()
                .map(|(name, text)| SavedDocument::new(key(name), *text)),
            [],
        ))
        .expect("dialogue");
    let snapshot = kernel.snapshot();
    let at = SourcePosition::new(1, 4).expect("position");
    let plan = snapshot
        .plan_rename_block(&key(documents[0].0), at, to)
        .expect("rename plan");
    let files = files
        .iter()
        .enumerate()
        .map(|(file, (kind, text))| BlockFile {
            file,
            kind: *kind,
            text: (*text).into(),
        });
    let renames = plan.rename_in_block_files(&snapshot.query(&CancellationToken::new()), files)?;
    Ok(renames
        .into_iter()
        .map(|rename| (rename.file, rename.renamed()))
        .collect())
}

const INN: (&str, &str) = ("inn.recite", ":: start default\n-> END\n");

#[test]
fn scenes_and_choice_keys_change_and_everything_else_stays_as_written() {
    let manifest = "[[scenes]]\nid = 'start'\nblock = 'start' # the way in\n\n\
                    [[scenes]]\nid = \"b\"\nblock = \"start\"\n\n[[scenes]]\nblock = \"other\"\n";
    let fixture = "[dialogue]\nscene = \"start\"\n\n[choices]\nother = \"start\"\n\
                   start = \"stew\" # hungry\nlast = \"start\"\n";
    let renamed = rename(
        &[INN],
        "arrival",
        &[
            (BlockFileKind::Manifest, manifest),
            (BlockFileKind::Fixture, "[choices]\nother = \"start\"\n"),
            (BlockFileKind::Fixture, fixture),
        ],
    );
    assert_eq!(
        renamed,
        Ok(vec![
            (
                0,
                manifest
                    .replace("block = 'start'", "block = 'arrival'")
                    .replace("block = \"start\"", "block = \"arrival\"")
            ),
            (2, fixture.replace("\nstart =", "\narrival =")),
        ])
    );
}

#[test]
fn a_key_gains_quotes_when_the_new_name_needs_them() {
    for (written, to, expected) in [
        ("start", "été", "\"été\""),
        ("start", "inn.arrival", "\"inn.arrival\""),
        ("'start'", "arrival", "'arrival'"),
        ("\"start\"", "arrival", "\"arrival\""),
    ] {
        for file in [
            format!("[choices]\n{written} = \"stew\"\n"),
            format!("choices.{written} = \"stew\"\n"),
            format!("choices = {{ {written} = \"stew\" }}\n"),
        ] {
            assert_eq!(
                rename(&[INN], to, &[(BlockFileKind::Fixture, &file)]),
                Ok(vec![(0, file.replace(written, expected))])
            );
        }
    }
}

#[test]
fn a_name_several_files_define_is_refused_only_where_something_names_it() {
    let documents = [INN, ("mill.recite", ":: start\n-> END\n")];
    let manifest = (BlockFileKind::Manifest, "[[scenes]]\nblock = \"start\"\n");
    let elsewhere = (BlockFileKind::Fixture, "[choices]\nother = \"stew\"\n");
    assert_eq!(rename(&documents, "arrival", &[elsewhere]), Ok(Vec::new()));
    assert_eq!(
        rename(&documents, "arrival", &[elsewhere, manifest]),
        Err(BlockFileRefusal::Shared { files: vec![1] })
    );
}

#[test]
fn a_fixture_that_already_uses_the_new_name_is_refused() {
    let both = "[choices]\nstart = \"stew\"\narrival = \"leave\"\n";
    assert_eq!(
        rename(&[INN], "arrival", &[(BlockFileKind::Fixture, both)]),
        Err(BlockFileRefusal::Taken { file: 0 })
    );
}
