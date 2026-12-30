{
  description = "Recite CLI and Writer";

  # CI pushes what main and releases build, so installs can download it instead of compiling.
  nixConfig = {
    extra-substituters = ["https://recite.cachix.org"];
    extra-trusted-public-keys = ["recite.cachix.org-1:V46RqKOLT1p60Ft9Ao4qHV6UH9zTCC2/N0MqhQ05U3Y="];
  };

  inputs = {
    crane.url = "github:ipetkov/crane/v0.24.0";
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    self,
    crane,
    nixpkgs,
    rust-overlay,
  }: let
    systems = ["x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin"];
    eachSystem = f: nixpkgs.lib.genAttrs systems (system: f system);
    packagesFor = system: let
      pkgs = import nixpkgs {
        inherit system;
        overlays = [rust-overlay.overlays.default];
      };
    in
      import ./nix/packages.nix {inherit pkgs crane;};
  in {
    overlays.default = final: _prev: {
      inherit (self.packages.${final.stdenv.hostPlatform.system}) recite recite-writer;
    };

    homeManagerModules.default = import ./nix/home-manager.nix self;

    packages = eachSystem (system: let
      packages = packagesFor system;
    in {
      inherit (packages) recite recite-writer;
      default = packages.recite-writer;
    });

    apps = eachSystem (system: let
      packages = packagesFor system;
    in {
      recite = {
        type = "app";
        program = "${packages.recite}/bin/recite";
      };
      recite-writer = {
        type = "app";
        program = "${packages.recite-writer}/bin/recite-writer";
      };
      default = self.apps.${system}.recite-writer;
    });

    checks = eachSystem (system: let
      packages = packagesFor system;
    in {
      inherit (packages) recite recite-writer;
      cli-smoke = packages.pkgs.runCommand "recite-smoke" {} ''
        ${packages.recite}/bin/recite --help > /dev/null
        ${packages.recite}/bin/recite lsp --help > /dev/null
        test ${packages.recite}/bin/recite -ef ${packages.recite}/bin/recite-lsp
        test "$(${packages.recite}/bin/recite --version)" = "recite ${packages.recite.version}"
        test "$(${packages.recite}/bin/recite-lsp --version)" = "recite-lsp ${packages.recite.version}"
        touch "$out"
      '';
      # Evaluates the Home Manager module against a stand-in for Home Manager's
      # `home.packages`, so the check needs no Home Manager input.
      home-manager-module = let
        evaluated = packages.pkgs.lib.evalModules {
          modules = [
            self.homeManagerModules.default
            {
              options.home.packages = packages.pkgs.lib.mkOption {
                type = packages.pkgs.lib.types.listOf packages.pkgs.lib.types.package;
                default = [];
              };
              config._module.args.pkgs = packages.pkgs;
              config.programs.recite = {
                enable = true;
                writer.enable = true;
              };
            }
          ];
        };
        installed = map (package: package.name) evaluated.config.home.packages;
      in
        assert installed == [packages.recite.name packages.recite-writer.name];
          packages.pkgs.runCommand "recite-home-manager-module" {} "touch $out";
      writer-smoke = packages.pkgs.runCommand "recite-writer-smoke" {} ''
        ${packages.recite-writer}/bin/recite-writer --help > /dev/null
        ${packages.recite-writer}/bin/recite-writer --version > /dev/null
        touch "$out"
      '';
    });

    devShells = eachSystem (system: let
      packages = packagesFor system;
      pkgs = packages.pkgs;
    in {
      default = pkgs.mkShell.override {stdenv = pkgs.clangStdenv;} {
        packages =
          [
            packages.rustToolchain
            pkgs.just
            pkgs.gettext
          ]
          ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [pkgs.xdg-utils]
          ++ packages.writerNativeInputs ++ packages.writerBuildInputs;
      };
    });
  };
}
