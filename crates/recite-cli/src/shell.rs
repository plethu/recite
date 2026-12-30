//! Commands printed for people to copy into a shell.
use std::path::Path;

use crate::fs::display_path;

/// `text` as one shell word, quoted when it holds anything a shell would read specially.
pub(crate) fn word(text: &str) -> String {
    let plain = !text.is_empty()
        && !text.starts_with('=')
        && text
            .chars()
            .all(|character| character.is_alphanumeric() || "-_./:=@+,%".contains(character));
    if plain {
        return text.to_owned();
    }
    // Double quotes still allow history expansion in interactive Bash.
    if text.contains('!') {
        return format!("'{}'", text.replace('\'', "'\\''"));
    }
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        if matches!(character, '"' | '\\' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

/// The command that plays the project at `root` from the working directory.
pub(crate) fn play_command(root: &Path) -> String {
    if root.as_os_str().is_empty() || root == Path::new(".") {
        return "recite play".to_owned();
    }
    format!("cd {} && recite play", word(&display_path(root)))
}

#[cfg(test)]
mod tests;
