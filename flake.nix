{
  description = "Curriculum: the module registry and its Nexus.";

  # The build base: nixpkgs, the Rust toolchain and the per-crate machinery,
  # shared with every repository on it. After editing Cargo.toml or Cargo.lock:
  #   nix run github:LiGoldragon/build-base#crate2nix -- generate
  inputs.base.url = "github:LiGoldragon/build-base";

  outputs =
    { self, base }:
    base.lib.workspaceOutputs {
      cargoNix = ./Cargo.nix;
      # Curriculum reads its sources' declarations, its roles and its
      # requests as datom; check its text lanes and workspace watcher too.
      memberChecks = { check, pkgs, ... }: {
        curriculum = (check "curriculum" [
          "default"
          "datom"
          "text"
          "watch"
        ]).overrideAttrs (old: {
          nativeBuildInputs = (old.nativeBuildInputs or [ ]) ++ [
            pkgs.gitMinimal
            pkgs.gnutar
          ];
        });
      };

      extraChecks =
        {
          pkgs,
          toolchain,
          check,
          doc,
          ...
        }:
        let
          manifest = builtins.fromTOML (builtins.readFile ./Cargo.toml);
          rust = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./src
              ./tests
              ./build.rs
            ];
          };
        in
        {
          # The tests under the default feature set alone.
          test-default = check "curriculum" [ "default" ];
          # rustfmt follows the library's modules, the generated ones among
          # them, which are committed already formatted.
          fmt = pkgs.runCommand "curriculum-fmt" { nativeBuildInputs = [ toolchain ]; } ''
            rustfmt --check --edition ${manifest.package.edition} \
              ${rust}/build.rs ${rust}/src/lib.rs ${rust}/src/bin/*.rs \
              ${rust}/src/*_main.rs ${rust}/tests/*.rs
            touch $out
          '';
          doc = doc "curriculum" [
            "default"
            "datom"
            "text"
            "watch"
          ] [ "-D" "warnings" ];
        };
    };
}
