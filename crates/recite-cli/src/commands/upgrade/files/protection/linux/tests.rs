use super::*;

#[test]
fn missing_or_unsupported_attributes_are_absent_but_denial_is_an_error() {
    assert_eq!(attribute_size(Err(Errno::NODATA)).unwrap(), None);
    assert_eq!(attribute_size(Err(Errno::OPNOTSUPP)).unwrap(), None);
    assert_eq!(attribute_size(Ok(0)).unwrap(), Some(0));
    assert_eq!(
        attribute_size(Err(Errno::ACCESS)).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn revoked_read_access_on_the_source_prevents_replacement_even_with_the_same_mode() {
    let source = tempfile::tempfile().unwrap();
    let stage = tempfile::NamedTempFile::new().unwrap();
    let user = if geteuid().as_raw() == 65534 {
        65533
    } else {
        65534
    };
    let set_read = |permissions| {
        set_attribute(
            &source,
            ACL,
            Some(&crate::linux_acl::acl(0, user, permissions)),
        )
        .unwrap();
    };
    set_read(4);
    let expected = Access::read(&source).unwrap();
    expected.apply(stage.as_file()).unwrap();
    expected.verify_replacement(&source, &stage).unwrap();

    set_read(0);
    assert_eq!(Access::read(&source).unwrap().mode, expected.mode);
    expected.verify_stage(&stage).unwrap();
    assert!(expected.verify_replacement(&source, &stage).is_err());
}

#[test]
fn verification_rejects_a_different_selinux_label() {
    let stage = tempfile::NamedTempFile::new().unwrap();
    let mut expected = Access::read(stage.as_file()).unwrap();
    expected.verify_stage(&stage).unwrap();
    expected.label.get_or_insert_default().push(b'x');
    assert!(expected.verify_stage(&stage).is_err());
    assert_eq!(stage.as_file().metadata().unwrap().len(), 0);
}

#[test]
fn verification_rejects_permissions_changed_on_the_stage() {
    let stage = tempfile::NamedTempFile::new().unwrap();
    let expected = Access::read(stage.as_file()).unwrap();
    let permissions = Permissions::from_mode(expected.mode ^ 0o040);
    stage.as_file().set_permissions(permissions).unwrap();
    assert!(expected.verify_stage(&stage).is_err());
}

#[test]
fn an_unassignable_group_cannot_fall_back_to_the_staging_group() {
    let stage = tempfile::NamedTempFile::new().unwrap();
    let mut expected = Access::read(stage.as_file()).unwrap();
    let original_group = expected.group;
    let different_group = if original_group.as_raw() == 65534 {
        65533
    } else {
        65534
    };
    // This account may be privileged enough to assign the other group.
    if fchown(stage.as_file(), None, Some(Gid::from_raw(different_group))).is_ok() {
        return;
    }
    expected.group = Gid::from_raw(different_group);
    assert!(expected.apply(stage.as_file()).is_err());
    let metadata = stage.as_file().metadata().unwrap();
    assert_eq!(metadata.gid(), original_group.as_raw());
    assert_eq!(metadata.len(), 0);
}
