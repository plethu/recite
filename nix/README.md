# Recite on Nix

The flake builds `recite` (the CLI and `recite-lsp`) and `recite-writer` from the repository's two
locked Cargo workspaces. It pins nixpkgs and rust-overlay in `flake.lock` and selects the Rust
version from `.config/mise/config.toml`. The [package definition](packages.nix) owns the Writer's
runtime libraries and desktop integration.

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
writer output installs a desktop entry and icon for `recite://` links. Installing or activating that
association belongs to the user's desktop/package manager. On Linux, the package supplies `msginit`
and `xdg-open` as PATH fallbacks; on macOS it supplies `msginit`. Configured editor and producer
commands still resolve from the user's PATH first.

The flake declares x86-64 and AArch64 Linux and macOS outputs. Evaluation alone does not establish
native build or desktop acceptance on every platform; record actual host results separately. The
smoke checks exercise headless CLI entry points, not GUI, accessibility, URL activation, or
installed-host integration. On Linux distributions outside NixOS, launching a Vulkan or OpenGL GUI
may also require host GPU driver integration (for example, nixGL); a successful package build or
`--help` run does not verify that desktop path.
