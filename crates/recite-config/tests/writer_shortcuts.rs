use recite_config::{
    Platform, PlatformRoots, UserConfigEdit, UserConfigStore, WriterCommand as C, WriterShortcut,
    WriterShortcuts, resolve_config_path,
};

#[test]
fn command_keys_deserialize_as_the_same_command() {
    for &command in C::ALL {
        let parsed = serde_json::from_value::<C>(command.key().into()).unwrap();
        assert_eq!(parsed, command);
    }
}

#[test]
fn conflicts_include_defaults_and_failed_edits_preserve_the_previous_binding() {
    let mut bindings = WriterShortcuts::default();
    let before = bindings.clone();
    let error = bindings
        .rebind(
            C::Commands,
            WriterShortcut::try_from("Primary+S".to_owned()).unwrap(),
        )
        .unwrap_err();
    assert!(error.to_string().contains("save"));
    assert_eq!(bindings, before);
    bindings.rebind(C::Save, WriterShortcut::default()).unwrap();
    bindings
        .rebind(
            C::Commands,
            WriterShortcut::try_from("Primary+S".to_owned()).unwrap(),
        )
        .unwrap();
    assert_eq!(bindings.binding(C::Save), "");
    assert_eq!(bindings.binding(C::Commands), "Primary+S");
}

#[test]
fn text_entry_and_reserved_keys_cannot_be_stolen_by_workspace_bindings() {
    for key in [
        "K",
        "Shift+K",
        "Primary+Z",
        "Primary+C",
        "Primary+Q",
        "F6",
        "F13",
        "F01",
        "+F8",
        "Primary++F8",
        "Primary+",
        "Alt+F4",
        "Primary+Primary+K",
        "Shift+Primary+K",
    ] {
        assert!(WriterShortcut::try_from(key.to_owned()).is_err(), "{key}");
    }
    for key in ["", "F8", "Primary+K", "Primary+Shift+K", "Primary+Alt+1"] {
        assert!(WriterShortcut::try_from(key.to_owned()).is_ok(), "{key}");
    }
}

#[test]
fn access_preferences_and_shortcuts_round_trip_and_invalid_files_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("user.toml");
    std::fs::write(
        &path,
        "# personal settings\nconfig_version = 1\n[ui]\nlocale = 'en-GB' # keep\n",
    )?;
    let store = UserConfigStore::new(resolve_config_path(
        Platform::Linux,
        &PlatformRoots::new(),
        Some(&path),
    )?);
    let mut bindings = WriterShortcuts::default();
    bindings.rebind(C::Commands, WriterShortcut::try_from("F8".to_owned())?)?;
    bindings.rebind(C::PaneLeft, WriterShortcut::try_from("F9".to_owned())?)?;
    bindings.rebind(C::SaveAll, WriterShortcut::default())?;
    store.update(&UserConfigEdit::WriterShortcuts(bindings.clone()))?;
    store.update(&UserConfigEdit::WriterMonochrome(true))?;
    store.update(&UserConfigEdit::WriterShortcutHints(true))?;
    let loaded = store.load()?;
    assert_eq!(loaded.config.writer.shortcuts, bindings);
    assert!(loaded.config.writer.monochrome && loaded.config.writer.shortcut_hints);
    let persisted = std::fs::read_to_string(&path)?;
    assert!(persisted.contains("locale = 'en-GB' # keep"));
    let document = persisted.parse::<toml::Table>()?;
    let shortcuts = &document["writer"]["shortcuts"];
    assert_eq!(shortcuts["commands"].as_str(), Some("F8"));
    assert_eq!(shortcuts["pane_left"].as_str(), Some("F9"));
    assert_eq!(shortcuts["save_all"].as_str(), Some(""));
    for invalid in [
        "commands = 'Primary+S'",
        "commands = 'K'",
        "commands = 'F8'\nsave = 'F8'",
        "apply = 'F8'",
        "unknown = 'F8'",
    ] {
        std::fs::write(
            &path,
            format!("config_version = 1\n[writer.shortcuts]\n{invalid}\n"),
        )?;
        assert!(store.load().is_err(), "{invalid}");
    }
    Ok(())
}
