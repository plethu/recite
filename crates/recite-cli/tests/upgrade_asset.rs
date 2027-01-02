use std::fs;

use recite_core::compiled::{
    CompiledInterpolationMode, FlatAssetError, FlatDialogue, encode_compiled_dialogue,
};
use recite_runtime::{
    DialogueEvent, EmptyDialogueContext, LocaleResolution, next_with,
    snapshot::decode_session_messagepack,
};
use tempfile::tempdir;

use crate::support::{OutputExt, recite, run};

#[cfg(target_os = "linux")]
#[path = "../src/tests/linux_acl.rs"]
pub(super) mod linux_acl;

const RELEASED: &[u8] = include_bytes!("../../../tests/support/literal_brackets_0_3_1.recitec");
const CONVERTED: &[u8] =
    include_bytes!("../../../tests/support/literal_brackets_0_3_1.flat.recitec");
const SAVE: &[u8] = include_bytes!("../../../tests/support/literal_brackets_0_3_1.save.bin");

#[test]
fn released_asset_upgrades_in_place_and_resumes_its_save() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let path = root.join("old.recitec");
    fs::write(&path, RELEASED).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let permissions = fs::metadata(&path).unwrap().permissions();
    let upgrade = || {
        let mut command = recite();
        command.current_dir(root).arg("upgrade");
        command
    };
    run(upgrade().arg("--dry-run"))
        .assert_success()
        .assert_stderr_contains("Would write flat asset");
    assert_eq!(fs::read(&path).unwrap(), RELEASED);
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);

    assert_eq!(
        FlatDialogue::read(RELEASED).unwrap_err(),
        FlatAssetError::LegacyMessagePack
    );
    assert!(
        FlatAssetError::LegacyMessagePack
            .to_string()
            .contains("recite upgrade FILE.recitec")
    );
    let original = FlatDialogue::read(CONVERTED)
        .unwrap()
        .materialize_dialogue()
        .unwrap();
    run(&mut upgrade())
        .assert_success()
        .assert_stderr_contains("Wrote flat asset");
    let flat = fs::read(&path).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().permissions(), permissions);
    assert_eq!(flat, CONVERTED);
    assert_eq!(flat, encode_compiled_dialogue(&original).unwrap());
    let view = FlatDialogue::read(&flat).unwrap();
    assert_eq!(
        view.content_fingerprint(),
        original.content_fingerprint().unwrap()
    );
    let asset = view.materialize_dialogue().unwrap();
    assert_eq!(asset, original);
    let mut session = decode_session_messagepack(&view, SAVE).unwrap();
    let DialogueEvent::Line(line) = next_with(
        &view,
        &mut session,
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )
    .unwrap() else {
        panic!("expected a line");
    };
    assert_eq!(line.id.as_str(), "note");
    assert_eq!(line.text, r"Read \[sic\] now.");

    let unchanged = same_file::Handle::from_path(&path).unwrap();
    run(&mut upgrade())
        .assert_success()
        .assert_stderr_contains("No upgrade changes needed.");
    assert_eq!(same_file::Handle::from_path(&path).unwrap(), unchanged);
    assert_eq!(fs::read(path).unwrap(), flat);
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}

#[test]
fn a_failed_status_write_does_not_report_a_committed_upgrade_as_failed() {
    let temp = tempdir().unwrap();
    let input = temp.path().join("old.recitec");
    let sink = temp.path().join("read-only");
    fs::write(&input, RELEASED).unwrap();
    fs::write(&sink, b"").unwrap();
    run(recite()
        .arg("upgrade")
        .arg(&input)
        .stderr(fs::File::open(&sink).unwrap()))
    .assert_success();
    FlatDialogue::read(&fs::read(&input).unwrap()).unwrap();
}

#[test]
fn explicit_output_is_idempotent_and_never_overwrites_conflicts_or_aliases() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let path = root.join("old.recitec");
    let output = root.join("flat.recitec");
    fs::write(&path, RELEASED).unwrap();
    let upgrade = || {
        let mut command = recite();
        command.current_dir(root).args(["upgrade", "old.recitec"]);
        command
    };
    run(upgrade().args(["-o", "flat.recitec", "--dry-run"])).assert_success();
    assert!(!output.exists());
    run(upgrade().args(["-o", "absent/flat.recitec", "--dry-run"])).assert_failure();
    assert!(!root.join("absent").exists());
    run(upgrade().args(["--output", "flat.recitec"])).assert_success();
    let bytes = fs::read(&output).unwrap();
    assert_eq!(bytes, CONVERTED);
    let unchanged = same_file::Handle::from_path(&output).unwrap();
    run(upgrade().args(["-o", "flat.recitec"]))
        .assert_success()
        .assert_stderr_contains("Already current");
    assert_eq!(same_file::Handle::from_path(&output).unwrap(), unchanged);

    run(recite()
        .current_dir(root)
        .args(["upgrade", "flat.recitec", "-o", "copy.recitec"]))
    .assert_success();
    assert_eq!(fs::read(root.join("copy.recitec")).unwrap(), bytes);

    fs::write(&output, b"keep").unwrap();
    for flag in [None, Some("--dry-run")] {
        run(upgrade().args(["-o", "flat.recitec"]).args(flag))
            .assert_failure()
            .assert_stderr_contains("already exists with different bytes");
    }
    fs::create_dir(root.join("dir")).unwrap();
    fs::hard_link(&path, root.join("same.recitec")).unwrap();
    for alias in ["old.recitec", "dir/../old.recitec", "same.recitec"] {
        run(upgrade().args(["-o", alias])).assert_failure();
    }
    assert_eq!(fs::read(&path).unwrap(), RELEASED);
    assert_eq!(fs::read(&output).unwrap(), b"keep");
}

#[test]
fn read_only_asset_is_refused_in_place_but_can_be_copied() {
    let temp = tempdir().unwrap();
    let input = temp.path().join("protected.recitec");
    let output = temp.path().join("copy.recitec");
    fs::write(&input, RELEASED).unwrap();
    let original = fs::metadata(&input).unwrap().permissions();
    let mut protected = original.clone();
    protected.set_readonly(true);
    fs::set_permissions(&input, protected).unwrap();
    for flag in [None, Some("--dry-run")] {
        let outcome = run(recite().arg("upgrade").arg(&input).args(flag));
        outcome
            .assert_failure()
            .assert_stderr_contains("Cannot safely replace");
        outcome.assert_stderr_contains("--output");
    }
    run(recite().arg("upgrade").arg(&input).arg("-o").arg(&output)).assert_success();
    assert_eq!(fs::read(&input).unwrap(), RELEASED);
    assert!(FlatDialogue::read(&fs::read(&output).unwrap()).is_ok());
    fs::set_permissions(input, original).unwrap();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn dry_run_checks_directory_access_for_both_publication_paths() {
    use std::os::unix::fs::PermissionsExt;

    if rustix::process::geteuid().is_root() {
        return;
    }
    let temp = tempdir().unwrap();
    let root = temp.path();
    let input = root.join("old.recitec");
    let output = root.join("new.recitec");
    fs::write(&input, RELEASED).unwrap();
    fs::set_permissions(root, fs::Permissions::from_mode(0o500)).unwrap();
    let upgrade = || {
        let mut command = recite();
        command.arg("upgrade").arg(&input).arg("--dry-run");
        command
    };
    let in_place = run(&mut upgrade());
    let separate = run(upgrade().arg("-o").arg(&output));
    fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
    in_place.assert_failure();
    separate.assert_failure();
    assert_eq!(fs::read(input).unwrap(), RELEASED);
    assert!(!output.exists());
}

#[cfg(target_os = "linux")]
#[test]
fn replacement_keeps_the_file_acl_and_does_not_inherit_the_directory_acl() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    use rustix::fs::{XattrFlags, getxattr, setxattr};
    use rustix::io::Errno;

    const ACCESS: &str = "system.posix_acl_access";
    const DEFAULT: &str = "system.posix_acl_default";

    let temp = tempdir().unwrap();
    let restricted = temp.path().join("acl.recitec");
    let ordinary = temp.path().join("ordinary.recitec");
    for path in [&restricted, &ordinary] {
        fs::write(path, RELEASED).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let user = rustix::process::geteuid().as_raw();
    let (file_grantee, directory_grantee) = if user == 65534 {
        (65533, 65534)
    } else {
        (65534, 65533)
    };
    // The named user can read, while the owning group has no rights despite the read mask.
    let file_acl = linux_acl::acl(0, file_grantee, 4);
    setxattr(&restricted, ACCESS, &file_acl, XattrFlags::empty()).unwrap();
    setxattr(
        temp.path(),
        DEFAULT,
        &linux_acl::acl(4, directory_grantee, 4),
        XattrFlags::empty(),
    )
    .unwrap();

    for (path, mode, expected_acl) in [
        (&restricted, 0o640, Some(file_acl.as_slice())),
        (&ordinary, 0o600, None),
    ] {
        let before = fs::metadata(path).unwrap();
        run(recite().arg("upgrade").arg(path)).assert_success();
        let after = fs::metadata(path).unwrap();
        assert_eq!(after.mode() & 0o777, mode);
        assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
        let mut bytes = [0; 256];
        let actual = getxattr(path, ACCESS, &mut bytes[..]);
        if let Some(expected) = expected_acl {
            assert_eq!(&bytes[..actual.unwrap()], expected);
        } else {
            assert_eq!(actual, Err(Errno::NODATA));
        }
        assert!(FlatDialogue::read(&fs::read(path).unwrap()).is_ok());
    }
}

#[test]
fn unsupported_and_malformed_payloads_leave_the_input_alone() {
    let temp = tempdir().unwrap();
    let input = temp.path().join("invalid.recitec");
    let flat = CONVERTED.to_vec();
    let mut future = flat.clone();
    future[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut corrupt = flat.clone();
    corrupt[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut trailing = RELEASED.to_vec();
    trailing.push(0);

    // The released asset's source table starts after its header and default block.
    let mut impossible = RELEASED[..76].to_vec();
    assert_eq!(RELEASED[76], 0x91);
    impossible.extend_from_slice(&[0xdd, 0xff, 0xff, 0xff, 0xff]);

    for (bytes, why) in [
        (future.as_slice(), "unsupported compiled asset format"),
        (b"not an asset", "unsupported compiled asset format"),
        (corrupt.as_slice(), "corrupt flat compiled asset"),
        (&flat[..flat.len() - 1], "corrupt flat compiled asset"),
        (
            &RELEASED[..RELEASED.len() - 1],
            "Could not decode legacy asset",
        ),
        (impossible.as_slice(), "Could not decode legacy asset"),
        (trailing.as_slice(), "trailing bytes"),
    ] {
        fs::write(&input, bytes).unwrap();
        run(recite().arg("upgrade").arg(&input))
            .assert_failure()
            .assert_stderr_contains(why);
        assert_eq!(fs::read(&input).unwrap(), bytes);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}

#[test]
fn historical_five_and_seven_field_lines_keep_their_canonical_identity() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("historical.recitec");
    // Remove trailing optional line fields from the released nine-field tuple.
    assert_eq!(&RELEASED[0xae..0xb4], b"\x99\xa4note");
    assert_eq!(&RELEASED[0xdd..0xe0], &[0x90, 0xc0, 0xc0]);
    for (width, kept_end, mode) in [
        (0x95, 0xcb, CompiledInterpolationMode::Legacy),
        (0x97, 0xde, CompiledInterpolationMode::Current),
    ] {
        let mut historical = RELEASED[..kept_end].to_vec();
        historical[0xae] = width;
        historical.extend_from_slice(&RELEASED[0xe0..]);
        let mut payload = FlatDialogue::read(CONVERTED)
            .unwrap()
            .materialize_dialogue()
            .unwrap()
            .into_payload();
        payload.lines[0].interpolation_mode = mode;
        let original = recite_core::compiled::CompiledDialogue::prepare(payload).unwrap();
        fs::write(&path, historical).unwrap();
        run(recite().arg("upgrade").arg(&path)).assert_success();
        let bytes = fs::read(&path).unwrap();
        if mode == CompiledInterpolationMode::Current {
            assert_eq!(bytes, CONVERTED);
        }
        let view = FlatDialogue::read(&bytes).unwrap();
        assert_eq!(
            view.content_fingerprint(),
            original.content_fingerprint().unwrap()
        );
        assert_eq!(view.materialize_dialogue().unwrap(), original);
    }
}

#[cfg(unix)]
#[test]
fn links_directories_and_fifos_are_refused_as_file_targets() {
    use std::os::unix::fs::symlink;

    let temp = tempdir().unwrap();
    let good = temp.path().join("old.recitec");
    fs::write(&good, RELEASED).unwrap();
    let link = temp.path().join("link.recitec");
    let dangling = temp.path().join("dangling.recitec");
    let fifo = temp.path().join("fifo.recitec");
    symlink(&good, &link).unwrap();
    symlink(temp.path().join("missing.recitec"), &dangling).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &fifo, rustix::fs::Mode::RUSR).unwrap();

    for target in [
        link.as_path(),
        dangling.as_path(),
        fifo.as_path(),
        temp.path(),
    ] {
        run_without_blocking(recite().arg("upgrade").arg(target))
            .assert_failure()
            .assert_stderr_contains("must be a regular file");
        run_without_blocking(recite().arg("upgrade").arg(&good).arg("-o").arg(target))
            .assert_failure()
            .assert_stderr_contains("must be a regular file");
    }
    assert_eq!(fs::read(&good).unwrap(), RELEASED);
    assert!(!temp.path().join("missing.recitec").exists());
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 4);
}

#[cfg(unix)]
fn run_without_blocking(command: &mut std::process::Command) -> std::process::Output {
    use std::{process::Stdio, time::Duration};
    use wait_timeout::ChildExt as _;

    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if child
        .wait_timeout(Duration::from_secs(10))
        .unwrap()
        .is_none()
    {
        child.kill().unwrap();
        child.wait().unwrap();
        panic!("upgrade blocked while checking a non-regular file");
    }
    child.wait_with_output().unwrap()
}
