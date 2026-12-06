//! `recite new`: a project to start from, whose scene plays straight away and whose fixture runs it
//! headlessly.

use std::io::{self, Write};
use std::path::Path;

use crate::args::NewArgs;
use crate::diagnostics::{Subject, report_success};
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

const MANIFEST: &str = r#"format_version = 1

[discovery]
# Runtime fixtures that `recite coverage` plays.
fixtures = ["tests/*.toml"]

[[scenes]]
id = "start"
asset = "build/main.recitec"
block = "start"
participants = ["innkeeper"]
"#;

const SCENE: &str = "\
:: start default speaker=innkeeper
# Change the words freely; keep each @id so translations and saves stay attached.

> @greeting
  Kitchen's nearly shut, but there's stew left if you don't mind it thick.

? @order_stew
  I'll take a bowl, thanks.
  -> serve_stew

? @decline_stew
  I ate on the road, thanks.
  -> END

:: serve_stew speaker=innkeeper

> @pour_bowl
  Grab a stool by the hearth. Bread's included, and I won't charge you for the spoon.

-> END
";

const FIXTURE: &str = r#"# A runtime fixture answers each prompt, so `recite run` and `recite coverage` can play the
# scene without anyone at the keyboard. The key names the prompt's block; the value is a choice ID.
[choices]
start = "order_stew"
"#;

const GITIGNORE: &str = "/build/\n";

const SCENE_FILE: &str = "src/main.recite";
/// The asset the manifest names, built from the scene so the project validates as created.
const ASSET: &str = "build/main.recitec";

const FILES: [(&str, &str); 4] = [
    ("recite.project.toml", MANIFEST),
    (SCENE_FILE, SCENE),
    ("tests/start.toml", FIXTURE),
    (".gitignore", GITIGNORE),
];

pub(super) fn run(
    args: NewArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let root = args.path;
    // Refuse before writing anything, so a clash never leaves half a project behind.
    if let Some(existing) = FILES
        .iter()
        .map(|(relative, _)| root.join(relative))
        .find(|path| path.exists())
    {
        return Err(CliError::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "{} already exists; recite new only writes into a folder without these files",
                display_path(&existing)
            ),
        )));
    }
    for (relative, contents) in FILES {
        write_new(&root.join(relative), contents)?;
    }
    super::write_compiled(
        &[root.join(SCENE_FILE)],
        None,
        &root.join(ASSET),
        stderr,
        messages,
    )?;
    let shown = display_path(&root);
    report_success(
        stderr,
        messages,
        Subject::Message(messages.format(MsgId::CliNewCreated, [("path", shown.as_str())])),
    )?;
    writeln!(
        stderr,
        "{}",
        messages.format(
            MsgId::CliNewNext,
            [("command", next_command(&root).as_str())]
        )
    )?;
    Ok(())
}

fn write_new(path: &Path, contents: &str) -> Result<(), CliError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(contents.as_bytes())?;
    Ok(())
}

fn next_command(root: &Path) -> String {
    if root.as_os_str().is_empty() || root == Path::new(".") {
        return "recite play".to_owned();
    }
    let shown = display_path(root);
    if shown.contains(char::is_whitespace) {
        format!("cd \"{shown}\" && recite play")
    } else {
        format!("cd {shown} && recite play")
    }
}
