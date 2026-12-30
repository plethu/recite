# Recite on Nix

The `recite` package installs one binary. Run `recite lsp` to start the language server. Editors
configured to run `recite-lsp` can use the symlink included in the package.

The flake builds `recite` and `recite-writer` from the two locked Cargo workspaces. It pins nixpkgs
and rust-overlay in `flake.lock` and selects the Rust version from `.config/mise/config.toml`. The
[package definition](packages.nix) handles Writer's runtime libraries and desktop integration.

From a committed checkout:

```sh
nix build .#recite
nix build .#recite-writer
nix run .#recite -- --help
nix run .#recite-writer -- --help

nix flake check
nix develop
```

## Install with Home Manager

Add the flake as an input and import its module:

```nix
{
  inputs.recite.url = "github:plethu/recite/v0.2.0";

  # In your Home Manager configuration:
  imports = [inputs.recite.homeManagerModules.default];
  programs.recite = {
    enable = true; # recite and recite-lsp
    writer.enable = true; # optional: the Writer preview
  };
}
```

`overlays.default` adds `recite` and `recite-writer` to nixpkgs for NixOS or other overlay-based
setups. Without a configuration, `nix profile install github:plethu/recite/v0.2.0#recite` installs
the CLI and language server.

For an untracked working copy, use `path:$PWD` in place of `.` so Nix includes new files. The Linux
Writer output installs a desktop entry and icon for `recite://` links; installing or activating that
association is up to the user's desktop or package manager. On Linux, the package supplies `msginit`
and `xdg-open` as PATH fallbacks; on macOS it supplies `msginit`. Configured editor and producer
commands still resolve from the user's PATH first.

The flake declares x86-64 and AArch64 Linux and macOS outputs. Evaluating the flake does not verify
native builds or desktop behaviour on every platform; record actual host results separately. The
smoke checks exercise headless CLI entry points, not the GUI, accessibility, URL activation, or
installed-host integration. On Linux distributions outside NixOS, launching a Vulkan or OpenGL GUI
may also need host GPU driver integration (for example, nixGL); a passing package build or `--help`
run does not test that desktop path.
