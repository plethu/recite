//! Moving a generated program's `bind=` lines to inputs changes nothing a player sees.

use proptest::prelude::*;
use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, SavedDocument, SnapshotGeneration, UpgradeSchemaAccess,
};
use recite_core::DocumentKey;
use recite_runtime::start_scene;
use recite_testkit::{answers, drive, program};

use super::support::{MAX_STEPS, RuntimeDialogue, compile_sources, failure, schema};

/// The sources with every `bind=` line respelled to read inputs.
fn upgraded(sources: &[(String, String)]) -> Result<Vec<(String, String)>, TestCaseError> {
    let mut kernel = AuthoringKernel::with_schema(schema()).map_err(failure)?;
    let documents = sources
        .iter()
        .map(|(path, text)| Ok(SavedDocument::new(DocumentKey::new(path)?, text.as_str())))
        .collect::<Result<Vec<_>, recite_core::DocumentKeyError>>()
        .map_err(failure)?;
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            documents,
            [],
        ))
        .map_err(failure)?;
    let upgrade = kernel
        .snapshot()
        .plan_inputs_upgrade(UpgradeSchemaAccess::ReadOnly)
        .map_err(failure)?;
    // The generated schema declares `count`, so nothing needs declaring or holding back.
    prop_assert_eq!(&upgrade.held, &[]);
    let mut upgraded = sources.to_vec();
    if let Some(plan) = &upgrade.plan {
        for (key, text) in plan.apply(kernel.snapshot()).map_err(failure)? {
            if let Some((_, source)) = upgraded.iter_mut().find(|(path, _)| path == key.as_str()) {
                *source = text;
            }
        }
    }
    Ok(upgraded)
}

proptest! {
    #[test]
    fn upgrading_to_inputs_keeps_every_observation(program in program(), answers in answers()) {
        let sources = program.sources();
        let upgraded = upgraded(&sources)?;
        prop_assert!(
            upgraded.iter().all(|(_, text)| !text.contains("bind=")),
            "{upgraded:#?}"
        );

        let before = compile_sources(&sources)?;
        let after = compile_sources(&upgraded)?;
        let session = start_scene(&before, None).map_err(failure)?;
        let expected = drive(
            &mut RuntimeDialogue::new(&before, session, &answers, Vec::new()),
            &answers,
            MAX_STEPS,
        );
        let session = start_scene(&after, None).map_err(failure)?;
        let actual = drive(
            &mut RuntimeDialogue::new(&after, session, &answers, Vec::new()),
            &answers,
            MAX_STEPS,
        );
        prop_assert_eq!(actual, expected);
    }
}
