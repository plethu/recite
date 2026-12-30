use crate::Result;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn configured_targets(config: &toml::Value) -> Result<BTreeSet<&str>> {
    let configured = config
        .get("dist")
        .and_then(|dist| dist.get("targets"))
        .and_then(toml::Value::as_array)
        .ok_or("missing configured distribution targets")?;
    let targets = configured
        .iter()
        .map(|target| target.as_str().ok_or("invalid distribution target"))
        .collect::<std::result::Result<BTreeSet<_>, _>>()?;
    if targets.is_empty() || targets.len() != configured.len() {
        return Err("configured distribution targets must be nonempty and unique".into());
    }
    Ok(targets)
}

pub(super) fn planned_assets(
    version: &str,
    path: &Path,
    files: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let plan: Value = serde_json::from_slice(&fs::read(path)?)?;
    if plan["announcement_tag"].as_str() != Some(&format!("v{version}")) {
        return Err("distribution plan has a different release tag".into());
    }
    let releases = plan["releases"]
        .as_array()
        .ok_or("distribution plan has no releases")?;
    let [release] = releases.as_slice() else {
        return Err("distribution plan must contain exactly one recite release".into());
    };
    if release["app_name"] != "recite" {
        return Err("distribution plan must contain exactly one recite release".into());
    }
    if release["app_version"].as_str() != Some(version) {
        return Err("distribution plan has a different component version".into());
    }

    let config = toml::from_str(&fs::read_to_string("dist-workspace.toml")?)?;
    let mut remaining_targets = configured_targets(&config)?;
    let artifact_ids = release["artifacts"]
        .as_array()
        .ok_or("missing release artifacts")?;
    let artifacts = plan["artifacts"]
        .as_object()
        .ok_or("distribution plan has no artifacts")?;
    let mut seen_ids = BTreeSet::new();
    let mut assets = BTreeMap::new();
    for id in artifact_ids {
        let id = id.as_str().ok_or("invalid release artifact ID")?;
        if !seen_ids.insert(id) {
            return Err(format!("duplicate release artifact: {id}").into());
        }
        let artifact = artifacts
            .get(id)
            .ok_or_else(|| format!("missing distribution artifact in plan: {id}"))?;
        if artifact["kind"]
            .as_str()
            .ok_or("distribution artifact has no kind")?
            == "executable-zip"
        {
            let [target] = artifact["target_triples"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
            else {
                return Err(
                    format!("distribution archive must specify exactly one target: {id}").into(),
                );
            };
            let target = target
                .as_str()
                .ok_or("invalid distribution archive target")?;
            if !remaining_targets.remove(target) {
                return Err(format!(
                    "unexpected or duplicate distribution archive target: {target}"
                )
                .into());
            }
        }

        let name = artifact["name"]
            .as_str()
            .ok_or("distribution artifact has no name")?;
        let source = format!("cli/{name}");
        if !files.contains_key(&source) {
            return Err(format!("missing planned distribution artifact: {name}").into());
        }
        if assets.insert(name.to_owned(), source).is_some() {
            return Err("public release asset names must be unique".into());
        }
    }
    if !remaining_targets.is_empty() {
        return Err("recite release must cover every configured distribution target".into());
    }
    if seen_ids.len() != artifacts.len() {
        return Err("distribution plan has artifacts outside the recite release".into());
    }
    Ok(assets)
}
