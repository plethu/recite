---
title: Packages and distribution
description: Where each Recite package is published, how to install it, and what to include in bug reports.
---

Prebuilt installers for `recite`, `recite-lsp`, and Writer are published on
[GitHub Releases](https://github.com/plethu/recite/releases/latest), alongside Homebrew, winget, and
Nix. From 0.3.0, each release also attaches the VS Code extension, the Godot addon and the Unity
package, until their marketplaces are wired up; the other editor integrations load from a checkout.

| Surface                | Distribution                                                                                 | Guide                                              |
| ---------------------- | -------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| **CLI &amp; LSP**      | Shell/PowerShell installers, Homebrew, winget, Cargo, Nix                                    | [Install](/getting-started/install/)               |
| **Writer (preview)**   | macOS `.dmg`, Windows `.exe`, Linux `.deb`, Nix                                              | [Install Writer](/getting-started/install/#writer) |
| **VS Code / VSCodium** | `.vsix` on GitHub Releases (Open VSX and VS Code Marketplace pending)                        | [Editors](/getting-started/editors/)               |
| **Neovim, Zed, Helix** | Loaded from checkout (Zed gallery pending)                                                   | [Editors](/getting-started/editors/)               |
| **Bevy**               | Crate / path dependency                                                                      | [Engine adapters](/adapters/)                      |
| **Godot, Unity**       | Addon `.zip` and UPM tarball on GitHub Releases (Asset Library and a Unity registry pending) | [Engine adapters](/adapters/)                      |
| **JavaScript**         | `@plethu/recite-runtime` on npm                                                              | [JavaScript](/adapters/javascript/)                |

## Building Writer packages from source

| Platform | Artifact                                                 | `recite://` links                                |
| -------- | -------------------------------------------------------- | ------------------------------------------------ |
| Linux    | Flatpak (`io.github.plethu.recite`) and `.deb`           | Desktop entry routes links to the running window |
| macOS    | Apple Silicon and Intel `.dmg`                           | Not registered yet                               |
| Windows  | Current-user NSIS `.exe`                                 | Not registered yet                               |
| Nix      | `github:plethu/recite#recite-writer` (Linux &amp; macOS) | Linux desktop entry                              |

Native packages build with `cargo-packager`:

```sh
mise -E packaging install cargo:cargo-packager
mise -E packaging exec -- python scripts/writer/package-writer.py
```

For Flatpak, run `scripts/writer/package-writer-flatpak.sh /path/to/output` with `flatpak-builder`
and the GNOME 50 / Rust 25.08 SDKs installed.

## Signing status and bug reports

Writer downloads are currently unsigned; [install Writer](/getting-started/install/#writer) lists
the macOS Gatekeeper and Windows SmartScreen steps. Release provenance and SHA-256 checksums ship
with every GitHub Release.

When filing a bug on the [issue tracker](https://github.com/plethu/recite/issues), include the
Recite version or commit SHA, your OS and architecture, engine version (if applicable), the exact
command you ran, and a small `.recite` + schema snippet that reproduces the issue.
