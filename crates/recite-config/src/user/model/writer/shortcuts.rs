//! Portable workspace shortcuts, validated before loading or saving.
use serde::Deserialize;
use std::collections::BTreeMap;

macro_rules! writer_commands {
    ($($variant:ident => $key:literal, $shortcut:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
        pub enum WriterCommand {
            $(#[serde(rename = $key)]
            $variant,)+
        }

        impl WriterCommand {
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$variant => $key,)+
                }
            }

            pub const fn default_shortcut(self) -> &'static str {
                match self {
                    $(Self::$variant => $shortcut,)+
                }
            }
        }
    };
}

writer_commands! {
    Script => "script", "Primary+1";
    Map => "map", "Primary+2";
    Source => "source", "Primary+3";
    Split => "split", "Primary+Shift+L";
    Focus => "focus", "Primary+Shift+F";
    Sidebar => "sidebar", "Primary+Shift+B";
    CopyLink => "copy_link", "";
    Commands => "commands", "Primary+Shift+P";
    GoTo => "go_to", "Primary+P";
    OpenProject => "open_project", "";
    Save => "save", "Primary+S";
    SaveAll => "save_all", "Primary+Shift+S";
    Apply => "apply", "";
    Undo => "undo", "";
    Redo => "redo", "";
    AddBeat => "add_beat", "";
    AddLine => "add_line", "";
    AddReply => "add_reply", "";
    Preview => "preview", "";
    Localise => "localise", "";
    Declarations => "declarations", "";
    Coverage => "coverage", "";
    Build => "build", "";
    Rename => "rename", "F2";
    Settings => "settings", "Primary+,";
    Back => "back", "";
    Forward => "forward", "";
    Find => "find", "";
    NextMatch => "next_match", "";
    PreviousMatch => "previous_match", "";
    PaneLeft => "pane_left", "";
    PaneRight => "pane_right", "";
    PaneUp => "pane_up", "";
    PaneDown => "pane_down", "";
    Close => "close", "";
}

impl WriterCommand {
    pub const fn rebindable(self) -> bool {
        !matches!(self, Self::Apply | Self::Undo | Self::Redo)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct ShortcutError(String);

/// A portable chord. Empty means disabled; Primary is Command on macOS and Ctrl elsewhere.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub struct WriterShortcut(String);
impl WriterShortcut {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl TryFrom<String> for WriterShortcut {
    type Error = ShortcutError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty() {
            return Ok(Self(value));
        }
        let (prefix, key) = value.rsplit_once('+').unwrap_or(("", value.as_str()));
        let modifiers: Vec<_> = if prefix.is_empty() {
            Vec::new()
        } else {
            prefix.split('+').collect()
        };
        let function = key
            .strip_prefix('F')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=12).contains(&n) && n != 6 && format!("F{n}") == key);
        let character = key.len() == 1
            && key
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b',');
        let canonical: Vec<_> = ["Primary", "Alt", "Shift"]
            .into_iter()
            .filter(|m| modifiers.contains(m))
            .collect();
        if value.starts_with('+')
            || canonical != modifiers
            || !(function || character && modifiers.contains(&"Primary"))
        {
            return Err(ShortcutError("Use Primary+Shift+K, Primary+1, or F1–F12 (except F6). Primary means Ctrl or Cmd. Leave blank to disable.".into()));
        }
        if [
            "Primary+Q",
            "Primary+C",
            "Primary+V",
            "Primary+X",
            "Primary+A",
            "Primary+Z",
            "Primary+Y",
            "Primary+Shift+Z",
            "Alt+F4",
        ]
        .contains(&value.as_str())
        {
            return Err(ShortcutError(
                "That combination belongs to text editing or the operating system.".into(),
            ));
        }
        Ok(Self(value))
    }
}

/// Overrides are checked against defaults too, so loading cannot introduce ambiguous dispatch.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(try_from = "BTreeMap<WriterCommand, WriterShortcut>")]
pub struct WriterShortcuts(BTreeMap<WriterCommand, WriterShortcut>);
impl WriterShortcuts {
    pub fn binding(&self, command: WriterCommand) -> &str {
        self.0
            .get(&command)
            .map_or(command.default_shortcut(), WriterShortcut::as_str)
    }
    pub fn overrides(&self) -> impl Iterator<Item = (WriterCommand, &WriterShortcut)> {
        self.0.iter().map(|(command, binding)| (*command, binding))
    }
    pub fn rebind(
        &mut self,
        command: WriterCommand,
        binding: WriterShortcut,
    ) -> Result<(), ShortcutError> {
        let mut next = self.0.clone();
        next.insert(command, binding);
        *self = Self::try_from(next)?;
        Ok(())
    }
}
impl TryFrom<BTreeMap<WriterCommand, WriterShortcut>> for WriterShortcuts {
    type Error = ShortcutError;
    fn try_from(value: BTreeMap<WriterCommand, WriterShortcut>) -> Result<Self, Self::Error> {
        if value.keys().any(|c| !c.rebindable()) {
            return Err(ShortcutError(
                "Apply, Undo and Redo belong to the focused editor.".into(),
            ));
        }
        let result = Self(value);
        let mut seen = BTreeMap::new();
        for command in WriterCommand::ALL {
            let binding = result.binding(*command);
            if !binding.is_empty()
                && let Some(other) = seen.insert(binding, command)
            {
                return Err(ShortcutError(format!(
                    "{binding} is assigned to both {} and {}. Disable or change one first.",
                    other.key(),
                    command.key()
                )));
            }
        }
        Ok(result)
    }
}
