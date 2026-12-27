use super::*;

#[test]
fn finishing_an_update_releases_the_lock_though_a_starting_program_holds_the_file()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("state.json");
    let first = UserFileTransaction::begin(&path)?;
    let inherited = first.lock.try_clone()?;
    assert!(matches!(
        UserFileTransaction::begin(&path),
        Err(ConfigWriteError::Locked { .. })
    ));
    drop(first);
    UserFileTransaction::begin(&path)?;
    drop(inherited);
    Ok(())
}
