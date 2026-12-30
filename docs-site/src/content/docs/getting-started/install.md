---
title: Install
description: Install the recite CLI and language server, and Writer if you want it.
---

The `recite` command includes the language server. Run `recite lsp` to start it over standard input
and output. The shell and PowerShell installers, Homebrew and Nix also provide the `recite-lsp`
command that editors use by default.

## macOS and Linux

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/plethu/recite/releases/latest/download/recite-installer.sh | sh
```

Or with [Homebrew](https://brew.sh/):

```bash
brew install plethu/tap/recite
```

If you installed the separate Homebrew language server, run `brew uninstall recite-lsp` before
installing or upgrading `plethu/tap/recite`. Both packages would otherwise link the same command.

## Windows

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/plethu/recite/releases/latest/download/recite-installer.ps1 | iex"
```

## Release archives

If you unpack a [release archive](https://github.com/plethu/recite/releases/latest) yourself, put
the executable on your `PATH`. For editors that start `recite-lsp`, run `ln -s recite recite-lsp` in
the same directory on macOS or Linux. On Windows, run `New-Item -ItemType HardLink -Path
recite-lsp.exe -Target .\recite.exe` in PowerShell. Recreate the link when you replace the
executable.

## Cargo, Nix, or from source

With Rust 1.100 or newer, from [rustup](https://rustup.rs/):

```bash
cargo install --locked recite
```

For editors that require the `recite-lsp` command, also run `cargo install --locked recite-lsp`. You
can skip this step if your editor accepts `recite` as the command and `lsp` as its argument.

With Nix, install directly from the flake:

```bash
nix profile install github:plethu/recite#recite
```

To download Recite already built instead of compiling it, add its binary cache first with `cachix
use recite`.

Home Manager users can add the flake input and enable the module (plus Writer if wanted):

```nix title="flake.nix"
{
  inputs.recite.url = "github:plethu/recite/v0.3.1";

  # In your Home Manager configuration:
  imports = [inputs.recite.homeManagerModules.default];
  programs.recite = {
    enable = true;        # recite and recite-lsp
    writer.enable = true; # optional: Writer preview
  };
}
```

`overlays.default` also exposes `recite` and `recite-writer` for NixOS or other overlay setups.

To build the latest development version instead, clone the repository and install from it:

```bash
git clone https://github.com/plethu/recite
cd recite
cargo install --locked --path crates/recite-cli
# Optional command for editors
cargo install --locked --path crates/recite-lsp
```

## Check the install

```bash
recite --version
recite lsp --help
```

If your editor runs `recite-lsp`, check that `recite-lsp --version` prints the same version number
as `recite --version`. Then [set up your editor](/getting-started/editors/).

## Shell completions

The Nix package installs completions for bash, zsh and fish. Release archives carry the scripts in a
`completions` folder, and Homebrew puts that folder in `$(brew --prefix)/share/recite`. Otherwise,
generate a script for your shell:

```bash
mkdir -p ~/.local/share/bash-completion/completions ~/.zfunc ~/.config/fish/completions
recite completions bash > ~/.local/share/bash-completion/completions/recite
recite completions zsh > ~/.zfunc/_recite # with fpath=(~/.zfunc $fpath) before compinit
recite completions fish > ~/.config/fish/completions/recite.fish
```

In PowerShell, add `recite completions powershell | Out-String | Invoke-Expression` to your profile.
Run the command again after upgrading so new commands complete too.

## Editor extension and engine packages

Each release from 0.3.0 also attaches the VS Code extension (`recite-vscode-*.vsix`), the Godot
addon (`recite-godot-addon-*.zip`) and the Unity package (`com.recite.dialogue-*.tgz`) to its
[GitHub release](https://github.com/plethu/recite/releases/latest). The Godot addon carries
libraries for Linux, macOS and Windows; the Unity package covers the same platforms except Linux on
Arm, which Unity's Editor doesn't run on. Until each is listed where its users look for it, download
it from there:

| Package           | Where it will be listed                  | Install from the release                                                      |
| ----------------- | ---------------------------------------- | ----------------------------------------------------------------------------- |
| VS Code extension | VS Code Marketplace and Open VSX         | `code --install-extension recite-vscode-*.vsix`, or `codium` for VSCodium     |
| Godot addon       | Godot Asset Library                      | Unzip into your project, then enable Recite in **Project Settings > Plugins** |
| Unity package     | A Unity package registry, not chosen yet | **Add package from tarball** in the Package Manager                           |

The [JavaScript](/adapters/javascript/) runtime is published to npm as `@plethu/recite-runtime`.

## Writer

Writer is a desktop app for writing and previewing scenes. It's still in preview. Download it from
the [latest release](https://github.com/plethu/recite/releases/latest): a `.dmg` for macOS, an
installer `.exe` for Windows, and a `.deb` or Flatpak bundle for Linux. Nix users can install
`github:plethu/recite#recite-writer`.

The downloads aren't signed yet. On macOS, the first launch is blocked: open **System Settings**,
then **Privacy & Security**, and choose **Open Anyway** for Writer. On Windows, SmartScreen may warn
about an unrecognised app; choose **More info**, then **Run anyway**.

## Next

[Create a project and play its first scene](/getting-started/first-scene/). The
[release notes](https://github.com/plethu/recite/blob/main/CHANGELOG.md) list what changed, and
[packaging](/guides/distribution/) covers building the packages yourself.
