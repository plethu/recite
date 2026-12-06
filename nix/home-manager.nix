# Home Manager module: `programs.recite.enable = true;` installs the `recite`
# CLI and the `recite-lsp` language server; `programs.recite.writer.enable`
# adds Writer, the preview authoring app.
self: {
  config,
  lib,
  pkgs,
  ...
}: let
  cfg = config.programs.recite;
  packages = self.packages.${pkgs.stdenv.hostPlatform.system};
in {
  options.programs.recite = {
    enable = lib.mkEnableOption "Recite, the dialogue compiler CLI and language server";

    package = lib.mkOption {
      type = lib.types.package;
      default = packages.recite;
      defaultText = lib.literalExpression "recite.packages.\${system}.recite";
      description = "The package that provides `recite` and `recite-lsp`.";
    };

    writer = {
      enable = lib.mkEnableOption "Recite Writer, the preview authoring app";

      package = lib.mkOption {
        type = lib.types.package;
        default = packages.recite-writer;
        defaultText = lib.literalExpression "recite.packages.\${system}.recite-writer";
        description = "The package that provides `recite-writer`.";
      };
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [cfg.package] ++ lib.optional cfg.writer.enable cfg.writer.package;
  };
}
