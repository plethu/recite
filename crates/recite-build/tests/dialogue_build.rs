use recite_build::{
    AssetError, DialogueBuild, ProjectBuildEngine, ProjectBuildRequest, build_dialogue,
};
use recite_compiler::authoring::{BuildControl, BuildEngine};
use recite_config::discover_project;
use recite_core::compiled::FlatDialogue;

use crate::support::project;

#[test]
fn one_build_gives_each_asset_exactly_as_the_engine_writes_it()
-> Result<(), Box<dyn std::error::Error>> {
    for with_schema in [false, true] {
        let (directory, request) = project(with_schema, 3)?;
        let discovery = discover_project(directory.path())?;
        let build = build_dialogue(&discovery, &BuildControl::new())?.ok_or("no scenes")?;
        let targets = request
            .targets()
            .iter()
            .map(|target| target.asset_id().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(build.assets(), targets);
        assert_eq!(build.dialogue().header.asset_id.as_str(), targets[0]);

        let candidates = ProjectBuildEngine::new(&request)
            .build(request.build_request(), &BuildControl::new())?;
        for (candidate, asset) in candidates.iter().zip(&targets) {
            let written = FlatDialogue::read(candidate.bytes())
                .and_then(|asset| asset.materialize_dialogue())?;
            let ours = build.clone().into_asset(asset)?.ok_or("asset missing")?;
            assert_eq!(ours, written, "{asset}");
        }
        assert!(build.into_asset("compiled/none.recitec")?.is_none());
    }
    Ok(())
}

#[test]
fn a_build_under_another_asset_compares_by_its_dialogue_alone()
-> Result<(), Box<dyn std::error::Error>> {
    let (directory, request) = project(false, 2)?;
    let build = build_dialogue(&discover_project(directory.path())?, &BuildControl::new())?
        .ok_or("no scenes")?;
    let second = request.targets()[1].asset_id();
    let baseline = build.clone().into_asset(second)?.ok_or("asset missing")?;
    assert_ne!(
        baseline.content_fingerprint().ok(),
        build.dialogue().content_fingerprint().ok()
    );

    let candidate = build.into_comparable(&baseline)?;
    assert_eq!(candidate.header.asset_id.as_str(), second);
    let fingerprint = candidate.content_fingerprint().ok();
    assert!(fingerprint.is_some());
    assert_eq!(fingerprint, baseline.content_fingerprint().ok());

    let single = DialogueBuild::single(candidate);
    assert_eq!(single.assets(), [second.to_owned()]);
    Ok(())
}

#[test]
fn a_build_lists_the_asset_its_dialogue_carries_first() -> Result<(), Box<dyn std::error::Error>> {
    let (directory, _) = project(false, 2)?;
    let build = build_dialogue(&discover_project(directory.path())?, &BuildControl::new())?
        .ok_or("no scenes")?;
    let [first, second] = build.assets() else {
        return Err("two assets".into());
    };
    let (first, second) = (first.clone(), second.clone());
    let own = build.clone().into_asset(&second)?.ok_or("asset missing")?;
    let rebuilt = DialogueBuild::new(own, vec![first.clone(), second.clone()]);
    assert_eq!(rebuilt.assets(), [second.as_str(), first.as_str()]);
    assert_eq!(rebuilt.dialogue().header.asset_id.as_str(), second);
    Ok(())
}

#[test]
fn a_malformed_project_reports_what_a_checked_preparation_reports()
-> Result<(), Box<dyn std::error::Error>> {
    let malformed: [&[(&str, &str)]; 3] = [
        // Lowering fails.
        &[("other", ":: other\n> @rthh7ab\n  Au revoir.\n:if\n")],
        // Lowering succeeds and validation fails.
        &[("other", ":: other\n> @rthh7ab\n  Au revoir.\n-> missing\n")],
        // One file fails to lower and another fails validation: the compile stops at the first,
        // and a checked preparation reports both.
        &[
            ("other", ":: other\n> @rthh7ab\n  Au revoir.\n:if\n"),
            (
                "start",
                ":: start default speaker=hazel\n> @ffee6p8\n  Bonjour.\n-> missing\n",
            ),
        ],
    ];
    for files in malformed {
        let (directory, _) = project(false, 2)?;
        for (name, source) in files {
            std::fs::write(
                directory.path().join(format!("dialogue/{name}.recite")),
                source,
            )?;
        }
        let discovery = discover_project(directory.path())?;
        let prepared = ProjectBuildRequest::prepare(directory.path())?;
        assert!(!prepared.is_ready(), "{files:?}");
        let Err(AssetError::Rejected(rejected)) = build_dialogue(&discovery, &BuildControl::new())
        else {
            return Err(format!("{files:?} was not rejected").into());
        };
        assert!(!rejected.diagnostics.is_empty(), "{files:?}");
        assert_eq!(rejected.diagnostics, prepared.diagnostics(), "{files:?}");
    }
    Ok(())
}
