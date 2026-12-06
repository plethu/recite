---
title: Editors
description: Use Recite through a ready-made integration or in any editor that speaks LSP.
---

Recite's language server, `recite-lsp`, brings diagnostics, completion, hover, go-to-definition,
references, rename and stable-ID fixes to any editor or IDE that speaks the Language Server
Protocol. Install it alongside the CLI, as the [install guide](/getting-started/install/) shows.

Ready-made integrations set the server up for you and add syntax highlighting:
[VS Code and VSCodium](https://github.com/plethu/recite/blob/main/editors/vscode/README.md),
[Neovim](https://github.com/plethu/recite/blob/main/editors/recite-neovim/README.md),
[Zed](https://github.com/plethu/recite/blob/main/editors/zed/README.md) and
[Helix](https://github.com/plethu/recite/blob/main/editors/helix/README.md).

In any other editor, register `recite-lsp` as the language server for files ending in `.recite`,
talking over standard input and output, with the folder that holds `recite.project.toml` as the
workspace root. Editors that highlight with Tree-sitter can use the
[Recite grammar](https://github.com/plethu/recite/tree/main/editors/recite-tree-sitter).

Writer, the standalone desktop app, needs none of this; its download is on the
[install page](/getting-started/install/#writer).
