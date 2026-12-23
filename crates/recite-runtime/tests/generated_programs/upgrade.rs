//! Upgrading a generated program changes nothing a player sees.

use proptest::prelude::*;
use recite_compiler::authoring::{MigrationOutcome, ProjectTexts, UpgradeSchema, upgrade_project};
use recite_core::DocumentKey;
use recite_runtime::start_scene;
use recite_testkit::{drive, host_states, program};

use super::support::{MAX_STEPS, RuntimeDialogue, compile_sources, failure, schema};

/// The sources after every migration.
fn upgraded(sources: &[(String, String)]) -> Result<Vec<(String, String)>, TestCaseError> {
    let texts = ProjectTexts {
        sources: sources
            .iter()
            .map(|(path, text)| Ok((DocumentKey::new(path)?, text.clone())))
            .collect::<Result<_, recite_core::DocumentKeyError>>()
            .map_err(failure)?,
        catalogs: Default::default(),
    };
    let upgrade =
        upgrade_project(texts, UpgradeSchema::ReadOnly(Box::new(schema()))).map_err(failure)?;
    // The generated schema declares `count`, so the inputs migration holds nothing back.
    for outcome in &upgrade.outcomes {
        if let MigrationOutcome::Inputs(inputs) = outcome {
            prop_assert_eq!(&inputs.held, &[]);
        }
    }
    Ok(upgrade
        .texts
        .sources
        .into_iter()
        .map(|(key, text)| (key.as_str().to_owned(), text))
        .collect())
}

proptest! {
    #[test]
    fn upgrading_keeps_every_observation(program in program(), host in host_states()) {
        let sources = program.sources();
        let upgraded = upgraded(&sources)?;
        prop_assert!(
            upgraded.iter().all(|(_, text)| !text.contains("bind=")),
            "{upgraded:#?}"
        );
        prop_assert!(
            upgraded.iter().all(|(_, text)| {
                text.matches("pass(").count() == text.matches("pass(from=").count()
            }),
            "{upgraded:#?}"
        );

        let before = compile_sources(&sources)?;
        let after = compile_sources(&upgraded)?;
        let session = start_scene(&before, None).map_err(failure)?;
        let expected = drive(
            &mut RuntimeDialogue::new(&before, session, &host, Vec::new()),
            &host,
            MAX_STEPS,
        );
        let session = start_scene(&after, None).map_err(failure)?;
        let actual = drive(
            &mut RuntimeDialogue::new(&after, session, &host, Vec::new()),
            &host,
            MAX_STEPS,
        );
        prop_assert_eq!(actual, expected);
    }
}
