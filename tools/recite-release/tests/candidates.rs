use serde_json::{Value, json};
use std::fs;

mod support;
use support::{Candidate, failure, git, success};

#[test]
fn numbered_channels_reject_ambiguous_or_invalid_versions() {
    let candidate = Candidate::new();
    for version in [
        "0.2.0-alpha.1",
        "0.2.0-beta.2",
        "0.2.0-rc.10",
        "0.2.0",
        "1.0.0",
    ] {
        success(&candidate.run(&["version", version]));
    }
    for version in [
        "v0.2.0",
        "0.2.0-beta",
        "0.2.0-beta.0",
        "0.2.0-rc.01",
        "0.2.0+build.1",
        "0.2.0-dev.1",
    ] {
        assert!(
            !candidate.run(&["version", version]).status.success(),
            "{version}"
        );
    }
}

#[test]
fn candidate_requires_clean_exact_source_and_prepared_versions() {
    let candidate = Candidate::new();
    success(&candidate.run(&["candidate", "0.2.0-beta.1", &candidate.commit]));
    failure(
        &candidate.run(&[
            "candidate",
            "0.2.0-beta.1",
            "0000000000000000000000000000000000000000",
        ]),
        "does not match",
    );
    failure(
        &candidate.run(&["candidate", "0.2.0-rc.1", &candidate.commit]),
        "prepare the product version",
    );
    let stale_npm = Candidate::new();
    stale_npm.write(
        "crates/recite-wasm/package/package.json",
        br#"{"version":"0.1.0"}"#,
    );
    git(
        stale_npm.root(),
        &[
            "commit",
            "--all",
            "--message",
            "Leave the npm version behind",
        ],
    );
    let commit = git(stale_npm.root(), &["rev-parse", "HEAD"]);
    failure(
        &stale_npm.run(&["candidate", "0.2.0-beta.1", &commit]),
        "npm package version differs",
    );
    candidate.write("Cargo.toml", b"[workspace.package]\nversion='0.2.0-rc.1'\n");
    failure(
        &candidate.run(&["candidate", "0.2.0-rc.1", &candidate.commit]),
        "uncommitted changes",
    );
}

#[test]
fn receipt_rejects_changed_missing_extra_and_wrong_identity_artifacts() {
    let candidate = Candidate::new();
    success(&candidate.seal());
    success(&candidate.verify());
    failure(
        &candidate.run(&[
            "verify",
            "0.2.0-rc.1",
            &candidate.commit,
            "receipt.json",
            "artifacts",
        ]),
        "different version or commit",
    );
    failure(
        &candidate.run(&[
            "verify",
            "0.2.0-beta.1",
            "bad-sha",
            "receipt.json",
            "artifacts",
        ]),
        "different version or commit",
    );
    candidate.write(
        "artifacts/cli/recite-x86_64-unknown-linux-gnu.tar.xz",
        b"changed archive",
    );
    failure(&candidate.verify(), "differ from");
    candidate.write(
        "artifacts/cli/recite-x86_64-unknown-linux-gnu.tar.xz",
        b"archive",
    );
    candidate.write("artifacts/extra", b"unexpected");
    failure(&candidate.verify(), "differ from");
    fs::remove_file(candidate.root().join("artifacts/extra")).unwrap();
    fs::remove_file(
        candidate
            .root()
            .join("artifacts/cli/recite-x86_64-unknown-linux-gnu.tar.xz"),
    )
    .unwrap();
    failure(&candidate.seal(), "missing planned distribution artifact");
    failure(&candidate.verify(), "differ from");
}

#[test]
fn receipt_requires_one_recite_release_at_the_prepared_version() {
    let candidate = Candidate::new();
    let plan: Value =
        serde_json::from_slice(&fs::read(candidate.root().join("plan.json")).unwrap()).unwrap();
    let release = &plan["releases"][0];
    let mut old_server = release.clone();
    old_server["app_name"] = json!("recite-lsp");
    let mut wrong_version = release.clone();
    wrong_version["app_version"] = json!("0.2.0-beta.2");

    for (releases, error) in [
        (json!([]), "exactly one recite release"),
        (json!([old_server]), "exactly one recite release"),
        (json!([release, old_server]), "exactly one recite release"),
        (json!([release, release]), "exactly one recite release"),
        (json!([wrong_version]), "different component version"),
    ] {
        let mut invalid = plan.clone();
        invalid["releases"] = releases;
        candidate.write("plan.json", &serde_json::to_vec(&invalid).unwrap());
        failure(&candidate.seal(), error);
    }

    let mut wrong_tag = plan;
    wrong_tag["announcement_tag"] = json!("v0.2.0-beta.2");
    candidate.write("plan.json", &serde_json::to_vec(&wrong_tag).unwrap());
    failure(&candidate.seal(), "different release tag");
}

#[test]
fn receipt_requires_one_archive_for_each_target() {
    const ARCHIVE: &str = "recite-aarch64-apple-darwin.tar.xz";
    let candidate = Candidate::new();
    let plan: Value =
        serde_json::from_slice(&fs::read(candidate.root().join("plan.json")).unwrap()).unwrap();
    for (targets, error) in [
        (Value::Null, "must specify exactly one target"),
        (json!([]), "must specify exactly one target"),
        (
            json!(["aarch64-apple-darwin", "x86_64-apple-darwin"]),
            "must specify exactly one target",
        ),
        (json!([false]), "invalid distribution archive target"),
        (
            json!(["aarch64-pc-windows-msvc"]),
            "unexpected or duplicate distribution archive target",
        ),
        (
            json!(["x86_64-apple-darwin"]),
            "unexpected or duplicate distribution archive target",
        ),
    ] {
        let mut invalid = plan.clone();
        invalid["artifacts"][ARCHIVE]["target_triples"] = targets;
        candidate.write("plan.json", &serde_json::to_vec(&invalid).unwrap());
        failure(&candidate.seal(), error);
    }

    let mut duplicate_id = plan.clone();
    duplicate_id["releases"][0]["artifacts"]
        .as_array_mut()
        .unwrap()
        .push(json!(ARCHIVE));
    candidate.write("plan.json", &serde_json::to_vec(&duplicate_id).unwrap());
    failure(&candidate.seal(), "duplicate release artifact");

    let mut orphan = plan.clone();
    orphan["artifacts"]["recite-lsp.tar.xz"] = json!({
        "name": "recite-lsp.tar.xz",
        "kind": "executable-zip",
        "target_triples": ["aarch64-apple-darwin"],
    });
    candidate.write("plan.json", &serde_json::to_vec(&orphan).unwrap());
    failure(&candidate.seal(), "artifacts outside the recite release");

    let mut missing_artifact = plan;
    missing_artifact["artifacts"]
        .as_object_mut()
        .unwrap()
        .remove(ARCHIVE);
    candidate.write("plan.json", &serde_json::to_vec(&missing_artifact).unwrap());
    failure(&candidate.seal(), "missing distribution artifact in plan");

    missing_artifact["releases"][0]["artifacts"]
        .as_array_mut()
        .unwrap()
        .retain(|id| id != ARCHIVE);
    candidate.write("plan.json", &serde_json::to_vec(&missing_artifact).unwrap());
    failure(&candidate.seal(), "every configured distribution target");
}

#[test]
fn incomplete_writer_groups_and_integrations_cannot_be_sealed() {
    let candidate = Candidate::new();
    fs::remove_dir_all(
        candidate
            .root()
            .join("artifacts/writer/recite-writer-macos-arm64-preview"),
    )
    .unwrap();
    failure(&candidate.seal(), "missing Writer candidate artifact group");
    candidate.artifacts();
    fs::remove_file(
        candidate
            .root()
            .join("artifacts/integrations/recite-godot-addon-0.2.0-beta.1.zip"),
    )
    .unwrap();
    failure(
        &candidate.seal(),
        "expected one Godot addon candidate artifact",
    );
    candidate.artifacts();
    candidate.write(
        "artifacts/integrations/com.recite.dialogue-0.0.9.tgz",
        b"stale package",
    );
    failure(
        &candidate.seal(),
        "expected one Unity package candidate artifact",
    );
    fs::remove_file(
        candidate
            .root()
            .join("artifacts/integrations/com.recite.dialogue-0.0.9.tgz"),
    )
    .unwrap();
    fs::remove_file(
        candidate
            .root()
            .join("artifacts/integrations/plethu-recite-runtime-0.2.0-beta.1.tgz"),
    )
    .unwrap();
    failure(
        &candidate.seal(),
        "expected one npm package candidate artifact",
    );
}

#[test]
fn public_assets_preserve_dist_urls_and_disambiguate_host_metadata() {
    let candidate = Candidate::new();
    for platform in ["linux-x86_64", "macos-arm64"] {
        candidate.write(
            &format!("artifacts/writer/recite-writer-{platform}-preview/runtime-abi.json"),
            b"abi",
        );
    }
    success(&candidate.seal());
    success(&candidate.run(&[
        "assets",
        "0.2.0-beta.1",
        &candidate.commit,
        "receipt.json",
        "artifacts",
        "assets",
    ]));
    assert!(
        candidate
            .root()
            .join("assets/recite-x86_64-unknown-linux-gnu.tar.xz")
            .is_file()
    );
    for integration in [
        "recite-vscode-0.1.0.vsix",
        "recite-godot-addon-0.2.0-beta.1.zip",
        "com.recite.dialogue-0.1.0.tgz",
        "plethu-recite-runtime-0.2.0-beta.1.tgz",
    ] {
        assert!(candidate.root().join("assets").join(integration).is_file());
    }
    assert!(
        candidate
            .root()
            .join("assets/recite-writer-linux-x86_64-preview-runtime-abi.json")
            .is_file()
    );
    assert!(
        candidate
            .root()
            .join("assets/recite-writer-macos-arm64-preview-runtime-abi.json")
            .is_file()
    );
    assert!(
        candidate
            .run(&[
                "assets",
                "0.2.0-beta.1",
                &candidate.commit,
                "receipt.json",
                "artifacts",
                "assets"
            ])
            .status
            .code()
            .is_some_and(|code| code != 0)
    );
}

#[test]
fn publication_requires_protected_workflow_origin_and_matching_run() {
    let candidate = Candidate::new();
    success(&candidate.seal());
    failure(
        &candidate.run(&["provenance", "receipt.json", "12", &candidate.commit]),
        "no hosted workflow",
    );
    let mut command = candidate.command(&[
        "seal",
        "0.2.0-beta.1",
        &candidate.commit,
        "plan.json",
        "artifacts",
        "receipt.json",
    ]);
    command
        .env("GITHUB_RUN_ID", "12")
        .env("GITHUB_SHA", &candidate.commit)
        .env(
            "GITHUB_WORKFLOW_REF",
            "plethu/recite/.github/workflows/release.yml@refs/heads/main",
        );
    success(&command.output().unwrap());
    success(&candidate.run(&["provenance", "receipt.json", "12", &candidate.commit]));
    failure(
        &candidate.run(&["provenance", "receipt.json", "13", &candidate.commit]),
        "approved release workflow",
    );
    let mut receipt: Value =
        serde_json::from_slice(&fs::read(candidate.root().join("receipt.json")).unwrap()).unwrap();
    receipt["workflow"]["reference"] =
        json!("plethu/recite/.github/workflows/release.yml@refs/heads/topic");
    candidate.write("receipt.json", &serde_json::to_vec(&receipt).unwrap());
    failure(
        &candidate.run(&["provenance", "receipt.json", "12", &candidate.commit]),
        "approved release workflow",
    );
}

#[test]
fn product_tag_must_be_annotated_and_identify_the_verified_commit() {
    let candidate = Candidate::new();
    git(candidate.root(), &["tag", "v0.2.0-beta.1"]);
    failure(
        &candidate.run(&["tag", "0.2.0-beta.1", &candidate.commit]),
        "must be annotated",
    );
    git(candidate.root(), &["tag", "-d", "v0.2.0-beta.1"]);
    git(
        candidate.root(),
        &[
            "-c",
            "tag.gpgsign=false",
            "tag",
            "-a",
            "v0.2.0-beta.1",
            "-m",
            "candidate",
        ],
    );
    success(&candidate.run(&["tag", "0.2.0-beta.1", &candidate.commit]));
    failure(
        &candidate.run(&[
            "tag",
            "0.2.0-beta.1",
            "0000000000000000000000000000000000000000",
        ]),
        "does not identify",
    );
}

#[test]
fn product_tag_accepts_only_main_or_its_own_maintenance_branch() {
    let candidate = Candidate::new();
    let tag = |name: &str| {
        git(
            candidate.root(),
            &["-c", "tag.gpgsign=false", "tag", "-a", name, "-m", "fix"],
        );
    };
    let main = git(candidate.root(), &["rev-parse", "HEAD~0"]);
    git(
        candidate.root(),
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    tag("v0.2.1");
    failure(
        &candidate.run(&["tag", "0.2.1", &candidate.commit]),
        "neither origin/main nor origin/release/v0-2",
    );
    git(
        candidate.root(),
        &[
            "update-ref",
            "refs/remotes/origin/release/v0-3",
            main.trim(),
        ],
    );
    failure(
        &candidate.run(&["tag", "0.2.1", &candidate.commit]),
        "neither origin/main nor origin/release/v0-2",
    );
    git(
        candidate.root(),
        &[
            "update-ref",
            "refs/remotes/origin/release/v0-2",
            main.trim(),
        ],
    );
    success(&candidate.run(&["tag", "0.2.1", &candidate.commit]));
}
