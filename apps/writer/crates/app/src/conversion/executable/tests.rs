use super::*;

#[cfg(unix)]
impl Cli {
    pub(in crate::conversion) fn for_test(path: &Path) -> Self {
        Self(Arc::new(OnceLock::from(
            Ok(Executable::read(path).unwrap()),
        )))
    }
}

#[test]
fn search_ignores_launch_directory_and_refuses_replacements() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().canonicalize().unwrap();
    let bin = cwd.join("bin");
    fs::create_dir(&bin).unwrap();
    for path in [cwd.join("recite"), bin.join("recite")] {
        fs::write(&path, "stub").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    assert!(Executable::read(Path::new("./recite")).is_none());
    let dirs = [PathBuf::new(), ".".into(), cwd.clone(), bin.clone()];
    let selected = search("recite", &cwd, dirs.into_iter()).unwrap();
    assert_eq!(selected.checked().unwrap(), bin.join("recite"));
    fs::write(bin.join("recite"), "different").unwrap();
    assert!(selected.checked().is_err());
}
