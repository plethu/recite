# Recite writer

The native application for editing Recite dialogue, built on Xilem. It is a preview. Script reads
and edits a beat, Map shows how beats branch and return, Localise edits PO catalogues, and preview
plays dialogue without running game effects. Source editing goes to your own editor.

From the repository root:

```sh
mise exec -- just writer run                      # project welcome screen
mise exec -- just writer run --project /path/to/project --document dialogue/scene.recite
mise exec -- just writer run --examples           # temporary examples; edits are not saved
mise exec -- just writer run --design-system      # control specimen; opens no project
mise exec -- just writer run --project /path/to/project --route 'recite://writer/write?beat=start'
mise exec -- just writer check
```

`--editor nvim` and repeated `--editor-arg` choose the external editor; without them Writer uses the
system's preferred application. Arguments are passed without a shell.

## Import and export

Use **Import from another tool** on Welcome or **Export project** in the Workspace menu. Confirm the
source format or choose an export format, then review the findings and enter a new destination
folder. Export uses the project saved on disk. Save your Writer changes first to include them.

Conversion requires a compatible `recite` CLI beside Writer or in an absolute directory on `PATH`
outside the launch directory. Set `RECITE_WRITER_CLI` to an absolute executable path to select a
specific installation. For flat JSON or CSV, enter the path to a field mapping JSON file after
selecting the format. For an articy:draft X manifest, choose **Change format** if Writer detects
JSON, then select **articy:draft X**. See `recite import --help` for the mapping options.

## Requirements

Builds need the platform graphics and window-system libraries and pkg-config. The workspace has its
own lockfile for the pinned toolkit forks. Creating a PO catalogue needs GNU gettext (`msginit` on
`PATH`), and so does the full test gate.

Writer bundles Latin, Cyrillic and Greek faces; other scripts use system fonts (on Linux, the Noto
families listed in [`assets/fonts/FONTS.md`](assets/fonts/FONTS.md)). Right-to-left text is shaped
within a line, but paragraphs are laid out left to right.

## Crates

- `crates/authoring` (`recite-writer-model`): source-preserving documents, edits and preview.
- `crates/session` (`recite-writer-session`): files, saves, recovery and configuration.
- `crates/app` (`recite-writer-app`): Writer state, workflows, policy and the application shell,
  with no GUI toolkit.
- `crates/xilem` (`recite-writer`): the native Xilem frontend that renders that state.

Put behaviour that does not need a widget in `crates/app`; the frontend should only present it,
adapt native input and call named app operations.

[Packaging](packaging.md) covers native packages, Flatpak and desktop links. Physical-host
acceptance is tracked in #237.
