---
title: Editors
description: Set up Recite in VS Code, VSCodium, Neovim, Zed, Helix, or any editor that speaks LSP.
---

Recite's language server, `recite-lsp`, brings diagnostics, completion, hover, go-to-definition,
references, version-safe rename, stable-ID quick fixes, an outline of each file's blocks, lines and
choices, folding, document formatting, and project-wide search for blocks and `@id`s to any editor
or IDE that speaks the Language Server Protocol. It also colours the names your schema declares.
Hints show who speaks each line and how many links lead to each block.

In a [fixture](/guides/testing-dialogue/) selected by `[discovery].fixtures`, the server completes
choices by ID or wording, shows what each one says, and reports any that don't exist or that the
scene can't reach. Find references and rename cover dialogue and fixtures together.

[Install Recite](/getting-started/install/) first. The editor integrations below start `recite-lsp`
by default. If you have only `recite`, set the server command to `recite` and pass `lsp` as the
first argument.

Writer, the standalone desktop app, needs no editor setup; its downloads are on the
[install page](/getting-started/install/#writer).

> Marketplace packages for VS Code, Open VSX (VSCodium, Cursor), and the Zed extension gallery are
> not published yet. Until they are, install the editor packages from a checkout as shown below.

## VS Code, VSCodium, and Open VSX editors

The extension registers `.recite` files, adds TextMate syntax highlighting, starts `recite-lsp`, and
exposes CLI commands for validation, compilation, extraction, runs, traces, watch, and project
conversion in the command palette.

Download `recite-vscode-*.vsix` from the
[latest release](https://github.com/plethu/recite/releases/latest), or build it from a repository
checkout, and install it:

```sh
bun run --filter recite-vscode package
code --install-extension editors/vscode/dist/recite-*.vsix
# Or for VSCodium:
codium --install-extension editors/vscode/dist/recite-*.vsix
```

By default the extension resolves `recite-lsp` and `recite` from `PATH`. Override them in settings
when needed:

```json title="settings.json"
{
  "recite.lsp.path": "/path/to/recite-lsp",
  "recite.cli.path": "/path/to/recite",
  "recite.lsp.projectRoot": "/path/to/your-game-dialogue"
}
```

Use **Recite: Rename block or stable ID** (`recite.renameBlock`) from the command palette to rename
a block or `@id` in dialogue, fixtures, PO catalogues and `recite.project.toml`. Native `F2` rename
is intentionally disabled because VS Code's `WorkspaceEdit` drops the server's document-version
checks before applying.

Use **Recite: Import from another tool…** or **Recite: Export project to…** to preview a conversion
in the Recite output channel. Choose a new destination folder and confirm after reviewing the
preview. The confirmation asks for explicit consent if anything changes or is left out.

In any editor's terminal, preview with `recite import INPUT --from FORMAT` or `recite export PROJECT
--to FORMAT`. Review the report, then repeat the command with `--output NEW-FOLDER`. To accept a
partial conversion, add `--accept-partial` to the write command.

## Neovim

The Neovim integration (`editors/recite-neovim`, Neovim 0.10.4+) needs no plugin manager. Add it to
`runtimepath` in `init.lua`:

```lua title="init.lua"
vim.opt.rtp:prepend("/absolute/path/to/recite/editors/recite-neovim")
```

To override the server path, root directory, or attach keymaps, call `setup` (or set
`vim.g.recite_options` before `runtimepath` loads):

```lua title="init.lua"
require("recite").setup({
  lsp = {
    cmd = { "/absolute/path/to/recite-lsp" },
    on_attach = function(client, bufnr)
      -- Add personal LSP mappings here; Recite installs no default keymaps.
    end,
  },
})
```

For Tree-sitter syntax highlighting, build the parser library from the checkout once:

```sh
mkdir -p editors/recite-neovim/parser
tree-sitter build editors/recite-tree-sitter \
  --output editors/recite-neovim/parser/recite.so
```

Use `recite.dll` on Windows. Available commands: `:ReciteValidate`, `:ReciteCompile`,
`:ReciteExtract`, `:ReciteRun`, `:ReciteTrace`, `:ReciteWatchStart`, `:ReciteWatchStop`, and
`:checkhealth recite`.

## Zed

Zed loads the extension from the checkout via **Extensions → Install Dev Extension** (or the command
palette action `zed: install dev extension`) pointed at `editors/zed`. Building the dev extension
requires Rust with the `wasm32-wasip2` target.

`recite-lsp` is resolved from `PATH`. To point Zed at a specific binary or config file:

```json title="settings.json"
{
  "lsp": {
    "recite-lsp": {
      "binary": {
        "path": "/path/to/recite-lsp",
        "arguments": [],
        "env": {
          "RECITE_CONFIG": "/path/to/recite/config.toml"
        }
      }
    }
  }
}
```

Zed also starts `recite-lsp` for TOML files to support fixtures. The server ignores all other TOML.
To keep it out of your other projects, turn it off in your user settings:

```json title="settings.json"
{
  "languages": {
    "TOML": { "language_servers": ["!recite-lsp", "..."] }
  }
}
```

The extension also provides static tasks for `validate`, `extract`, `compile` (to a sibling
`.recitec`), and `watch`, using `recite` from `PATH`.

## Helix

Merge the `[language-server.recite-lsp]`, `[[language]]`, and `[[grammar]]` tables from
`editors/helix/languages.toml` into `~/.config/helix/languages.toml` (don't overwrite an existing
file—its `use-grammars` table only enables `recite`), and copy
`editors/helix/runtime/queries/recite/highlights.scm` into
`~/.config/helix/runtime/queries/recite/highlights.scm`.

The `[[language]]` table for `toml` starts `recite-lsp` for fixtures. Put it in the project's
`.helix/languages.toml` instead if you don't want the server in your other TOML files.

Then fetch and build the Tree-sitter grammar:

```sh
hx --grammar fetch
hx --grammar build
```

Helix picks the topmost `recite.project.toml` between a file and the workspace root; open the
intended project root directly if you keep nested projects in one repository.

## Any other LSP editor

Run `recite lsp` or `recite-lsp` for `.recite` files over standard input and output, using the
directory containing `recite.project.toml` as the workspace root. Register it for TOML files too if
you want help in fixtures. Editors that highlight with Tree-sitter can use the grammar in
[`editors/recite-tree-sitter`](https://github.com/plethu/recite/tree/main/editors/recite-tree-sitter).
