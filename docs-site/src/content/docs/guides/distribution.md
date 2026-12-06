---
title: Preparing and checking packages
description: Find package procedures and release acceptance requirements.
---

Use each package's own installation and upgrade instructions. Record the source revision, artefact
hash, and tested OS and architecture; a numbered developer preview does not count as serious-v1
acceptance.

| Surface                            | Package procedures                                                                          |
| ---------------------------------- | ------------------------------------------------------------------------------------------- |
| CLI and LSP                        | [Installation](/getting-started/install/)                                                   |
| Writer native packages and Flatpak | [Writer packaging](https://github.com/plethu/recite/blob/main/apps/writer/packaging.md)     |
| Nix                                | [Flake setup](https://github.com/plethu/recite/blob/main/nix/README.md)                     |
| VS Code/VSCodium                   | [Extension guide](https://github.com/plethu/recite/blob/main/editors/vscode/README.md)      |
| Neovim                             | [Package guide](https://github.com/plethu/recite/blob/main/editors/recite-neovim/README.md) |
| Zed                                | [Extension guide](https://github.com/plethu/recite/blob/main/editors/zed/README.md)         |
| Bevy, Godot and Unity              | [Engine guides](/adapters/)                                                                 |

## Signing and release records

The
[release workflow](https://github.com/plethu/recite/blob/main/CONTRIBUTING.md#preparing-and-publishing-releases)
covers candidate validation, signatures, publication and unresolved limits. Package builds and
checksums do not prove signing, notarisation, store acceptance, desktop integration or
accessibility. Those claims need results for the shipped candidate and declared host profile.

When filing a bug report, include the revision, package hash, engine or runtime version when
applicable, OS and architecture, exact command, and a small source and schema fixture. Remove
private content before sharing it through the
[issue tracker](https://github.com/plethu/recite/issues).
