---
title: Install
description: Install the recite CLI and language server, and Writer if you want it.
---

Recite has two command-line programs: `recite`, which checks, builds, plays and tests dialogue, and
`recite-lsp`, the language server your editor starts for diagnostics and completion. Install both in
whichever way suits your system.

## macOS and Linux

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/plethu/recite/releases/latest/download/recite-installer.sh | sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/plethu/recite/releases/latest/download/recite-lsp-installer.sh | sh
```

Or with [Homebrew](https://brew.sh/):

```bash
brew install plethu/tap/recite plethu/tap/recite-lsp
```

## Windows

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/plethu/recite/releases/latest/download/recite-installer.ps1 | iex"
powershell -ExecutionPolicy Bypass -c "irm https://github.com/plethu/recite/releases/latest/download/recite-lsp-installer.ps1 | iex"
```

Or with winget:

```powershell
winget install Plethu.Recite
winget install Plethu.ReciteLanguageServer
```

Microsoft reviews each new winget version before it appears, so a release can reach the installer
script a few days before it reaches winget.

## Cargo, Nix, or from source

With Rust 1.96 or newer, from [rustup](https://rustup.rs/):

```bash
cargo install --locked recite recite-lsp
```

With Nix, `nix profile install github:plethu/recite#recite` installs both programs. Home Manager
users can import the flake's module and set `programs.recite.enable = true`; the
[Nix notes](https://github.com/plethu/recite/blob/main/nix/README.md) show the configuration.

To build the latest development version instead, clone the repository and install from it:

```bash
git clone https://github.com/plethu/recite
cd recite
cargo install --locked --path crates/recite-cli
cargo install --locked --path crates/recite-lsp
```

## Check the install

```bash
recite --version
recite-lsp --version
```

Both print the same version. Then set up your editor with the
[VS Code](https://github.com/plethu/recite/blob/main/editors/vscode/README.md),
[Neovim](https://github.com/plethu/recite/blob/main/editors/recite-neovim/README.md) or
[Zed](https://github.com/plethu/recite/blob/main/editors/zed/README.md) instructions, or carry on
without one.

## Writer

Writer is a desktop app for writing and previewing scenes, still a preview. Download it from the
[latest release](https://github.com/plethu/recite/releases/latest): a `.dmg` for macOS, an installer
`.exe` for Windows, and a `.deb` or Flatpak bundle for Linux. Nix users can install
`github:plethu/recite#recite-writer`.

The downloads aren't signed yet. On macOS, the first launch is blocked: open **System Settings**,
then **Privacy & Security**, and choose **Open Anyway** for Writer. On Windows, SmartScreen may warn
about an unrecognised app; choose **More info**, then **Run anyway**.

## Next

[Create a project and play its first scene](/getting-started/first-scene/). The
[release notes](https://github.com/plethu/recite/blob/main/CHANGELOG.md) list what changed, and
[packaging](/guides/distribution/) covers building the packages yourself.
