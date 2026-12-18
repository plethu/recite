//! `recite new`: a project to start from, whose scene plays straight away and whose fixture runs it
//! headlessly.

use std::io::{self, Write};

use crate::args::NewArgs;
use crate::diagnostics::{Subject, report_success};
use crate::error::CliError;
use crate::fs::{display_path, write_new};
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

const FIXTURE: &str = r#"# This runtime fixture runs the `start` scene and lists the choice to take at each prompt.
# `recite run` and `recite coverage` use it to run the scene without keyboard input. Each key
# under [choices] is a prompt's block name, and each value is a choice ID.
[dialogue]
scene = "start"

[choices]
start = "order_stew"
"#;

const GITIGNORE: &str = "/build/\n";

/// The check loop for whoever owns the project, people and coding agents alike. Every command in
/// its code block is run against a new project by a test, so it stays accurate.
const README: &str = "\
# Dialogue project

Made with `recite new`. The script in `src/` belongs to its writers: Recite's tools assign IDs and
check the project, and the words are written by people.

Write new lines and choices without an `@id`, then check and rebuild:

```sh
recite id assign
recite compile
recite project validate
recite run build/main.recitec --fixture tests/start.toml
```

`recite id assign` gives each new line and choice its `@id` and never changes one that exists, so
keep every `@id` you see: translations, recordings and saved games are attached to it. `recite
compile` rebuilds `build/main.recitec`, `recite project validate` checks the sources and that the
asset is current, and `recite run` plays the scene with the choices in `tests/start.toml`. To play it
yourself, run `recite play`.
";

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
        write_new(&root.join(relative), contents.as_bytes())?;
    }
    // A folder's own README is the owner's; theirs stays and this one isn't written.
    let readme = root.join("README.md");
    if !readme.exists() {
        write_new(&readme, README.as_bytes())?;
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
        Subject::Message(messages.format(MsgId::CliProjectCreated, [("path", shown.as_str())])),
    )?;
    writeln!(
        stderr,
        "{}",
        messages.format(
            MsgId::CliProjectNext,
            [("command", crate::shell::play_command(&root).as_str())]
        )
    )?;
    Ok(())
}
