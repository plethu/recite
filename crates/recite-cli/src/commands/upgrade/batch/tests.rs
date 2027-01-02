use super::*;
use crate::i18n::UiLocale;

#[test]
fn a_late_changed_input_reports_partial_publication_and_can_retry() {
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("a.recitec");
    let last = temp.path().join("z.recitec");
    let legacy = include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.recitec");
    for path in [&first, &last] {
        fs::write(path, legacy).unwrap();
    }
    struct ChangeOnNotice<'a> {
        path: &'a Path,
        output: Vec<u8>,
    }
    impl Write for ChangeOnNotice<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.output.is_empty() {
                fs::write(self.path, b"changed after planning")?;
            }
            self.output.write(bytes)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let plan = || Batch::plan(temp.path(), [first.clone(), last.clone()], |_, _| false).unwrap();
    let messages = Messages::load(&UiLocale::default()).unwrap();
    let mut stderr = ChangeOnNotice {
        path: &last,
        output: Vec::new(),
    };
    assert!(
        plan()
            .run(None, false, false, &mut stderr, &messages)
            .is_err()
    );
    assert!(
        String::from_utf8(stderr.output)
            .unwrap()
            .contains("Some changes were already applied")
    );
    let converted = fs::read(&first).unwrap();
    FlatDialogue::read(&converted).unwrap();
    assert_eq!(fs::read(&last).unwrap(), b"changed after planning");
    fs::write(&last, legacy).unwrap();
    plan()
        .run(None, false, false, &mut Vec::new(), &messages)
        .unwrap();
    assert_eq!(fs::read(last).unwrap(), converted);
}

#[cfg(target_os = "linux")]
#[test]
fn mixed_batch_retains_recovery_and_retries_after_text_publication_fails() {
    use tempfile::NamedTempFile;

    use crate::commands::project::upgrade::{self, TextStep};
    use crate::commands::project_files::ProjectFiles;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Race {
        None,
        BeforeVerification,
        AtomicSave,
        Missing,
    }
    const LEGACY: &[u8] =
        include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.recitec");
    const FLAT: &[u8] =
        include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.flat.recitec");
    const OLD: &str = "fn result() -> recite_runtime::preview::ConditionAnswer { todo!() }\n";
    const NEW: &str =
        "fn result() -> recite_runtime::preview::PreviewConditionResult { todo!() }\n";
    const USER_EDIT: &str = "// Saved by the user.\n";
    let messages = Messages::load(&UiLocale::default()).unwrap();

    for race in [
        Race::None,
        Race::BeforeVerification,
        Race::AtomicSave,
        Race::Missing,
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let src = root.join("src");
        fs::create_dir(&src).unwrap();
        let first = src.join("a.rs");
        let last = src.join("z.rs");
        let asset = root.join("scene.recitec");
        let old_with_bom = format!("\u{feff}{OLD}");
        let saved = format!("{USER_EDIT}{OLD}");
        let upgraded_save = format!("{USER_EDIT}{NEW}");
        let later = format!("// Later edit.\n{OLD}");
        fs::write(&first, &old_with_bom).unwrap();
        fs::write(&last, OLD).unwrap();
        fs::write(&asset, LEGACY).unwrap();
        fs::write(root.join("scene.recite"), ":: start default\n-> END\n").unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"game\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            root.join("recite.project.toml"),
            concat!(
                "format_version = 1\n",
                "[[scenes]]\nid = \"first\"\nasset = \"scene.recitec\"\nblock = \"start\"\n",
            ),
        )
        .unwrap();

        let text = || {
            let discovery = recite_config::discover_project(root).unwrap();
            let mut stderr = Vec::new();
            let project =
                ProjectFiles::from_report(&discovery, &[], &mut stderr, &messages).unwrap();
            upgrade::plan_files(&project, &discovery, None, &mut stderr, &messages).unwrap()
        };
        let batch = || Batch::plan(root, [asset.clone()], |_, _| false).unwrap();
        let mut stderr = Vec::new();
        let mut exchanged = false;
        let error = batch()
            .run_with(
                Some(&text()),
                false,
                false,
                &mut stderr,
                &messages,
                |publication| {
                    publication.write_with(|step, path| {
                        assert_eq!(path, first);
                        match step {
                            TextStep::Published => {
                                assert_eq!(fs::read(&asset).unwrap(), FLAT);
                                assert_eq!(
                                    fs::read_to_string(path).unwrap(),
                                    format!("\u{feff}{NEW}")
                                );
                                if race == Race::BeforeVerification {
                                    fs::write(path, &saved).unwrap();
                                }
                                fs::write(&last, &later).unwrap();
                            }
                            TextStep::BeforeExchange => {
                                exchanged = true;
                                match race {
                                    Race::AtomicSave => {
                                        let mut stage = NamedTempFile::new_in(&src).unwrap();
                                        stage.write_all(saved.as_bytes()).unwrap();
                                        stage.persist(path).unwrap();
                                    }
                                    Race::Missing => fs::remove_file(path).unwrap(),
                                    Race::None | Race::BeforeVerification => {}
                                }
                            }
                        }
                    })
                },
            )
            .unwrap_err();
        assert_eq!(exchanged, race != Race::BeforeVerification);
        assert!(
            String::from_utf8(stderr)
                .unwrap()
                .contains("Some changes were already applied")
        );
        assert_eq!(fs::read(&asset).unwrap(), FLAT);
        assert_eq!(fs::read_to_string(&last).unwrap(), later);
        let recovery = match race {
            Race::None => {
                assert!(!matches!(error, CliError::WriteUnrestored { .. }));
                assert_eq!(fs::read_to_string(&first).unwrap(), old_with_bom);
                None
            }
            _ => {
                if race == Race::Missing {
                    assert!(!first.exists());
                } else {
                    assert_eq!(fs::read_to_string(&first).unwrap(), saved);
                }
                let message = error.to_user_message(&messages);
                let CliError::WriteUnrestored { backups, .. } = error else {
                    panic!("expected retained original for {race:?}");
                };
                let [(target, backup)] = backups.as_slice() else {
                    panic!("expected one recovery path: {backups:?}");
                };
                assert_eq!(target, &first);
                assert_eq!(fs::read_to_string(backup).unwrap(), old_with_bom);
                assert!(message.contains("compare the current files"));
                assert!(message.contains(&display_path(backup)));
                Some(backup.clone())
            }
        };

        batch()
            .run(Some(&text()), false, false, &mut Vec::new(), &messages)
            .unwrap();
        assert_eq!(fs::read(&asset).unwrap(), FLAT);
        assert_eq!(
            fs::read_to_string(&last).unwrap(),
            format!("// Later edit.\n{NEW}")
        );
        match race {
            Race::None => assert_eq!(
                fs::read_to_string(&first).unwrap(),
                format!("\u{feff}{NEW}")
            ),
            Race::Missing => assert!(!first.exists()),
            _ => assert_eq!(fs::read_to_string(&first).unwrap(), upgraded_save),
        }
        assert_eq!(
            fs::read_dir(&src).unwrap().count(),
            2 + usize::from(matches!(race, Race::BeforeVerification | Race::AtomicSave))
        );
        if let Some(backup) = recovery {
            assert_eq!(fs::read_to_string(&backup).unwrap(), old_with_bom);
            assert_eq!(fs::read_dir(backup.parent().unwrap()).unwrap().count(), 1);
        }
        let mut noop = Vec::new();
        batch()
            .run(Some(&text()), false, false, &mut noop, &messages)
            .unwrap();
        assert!(
            String::from_utf8(noop)
                .unwrap()
                .contains("No upgrade changes needed")
        );
    }
}
