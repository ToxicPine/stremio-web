{
  description = "Stremio core bindings for web and Android";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
    stremio-core = {
      url = "github:Stremio/stremio-core/9d3dee7f58f5a8931039d220a27c4590769231c8";
      flake = false;
    };
    bun-darwin-aarch64 = {
      url = "file+https://github.com/oven-sh/bun/releases/download/canary/bun-darwin-aarch64.zip";
      flake = false;
    };
    bun-linux-aarch64 = {
      url = "file+https://github.com/oven-sh/bun/releases/download/canary/bun-linux-aarch64.zip";
      flake = false;
    };
    bun-linux-x64-baseline = {
      url = "file+https://github.com/oven-sh/bun/releases/download/canary/bun-linux-x64-baseline.zip";
      flake = false;
    };
  };

  outputs =
    inputs@{
      self,
      nixpkgs,
      rust-overlay,
      stremio-core,
      ...
    }:
    let
      forAllSystems = nixpkgs.lib.genAttrs [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      overlay = final: prev: {
        bun = prev.callPackage ./nix/bun.nix {
          inherit inputs;
          bun = prev.bun;
        };
      };
      pkgsFor =
        system:
        import nixpkgs {
          inherit system;
          overlays = [
            rust-overlay.overlays.default
            overlay
          ];
          config = {
            allowUnfree = true;
            android_sdk.accept_license = true;
          };
        };
    in
    {
      overlays.default = overlay;
      checks = forAllSystems (system: {
        android = (pkgsFor system).callPackage ./nix/android-check.nix {
          bindings = self.packages.${system}.kotlin;
        };
        expo = (pkgsFor system).callPackage ./nix/expo-check.nix {
          bindings = self.packages.${system}.kotlin;
        };
      });
      packages = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
        in
        rec {
          default = bindings;
          bindings = pkgs.callPackage ./nix/bindings.nix {
            coreSource = stremio-core;
            inherit types;
          };
          types = pkgs.callPackage ./nix/types.nix { };
          kotlin = pkgs.callPackage ./nix/native.nix {
            coreSource = stremio-core;
            inherit types;
          };
          android = pkgs.callPackage ./nix/android.nix {
            coreSource = stremio-core;
            inherit kotlin;
          };
          bun = pkgs.bun;
          rustfmt = pkgs.rust-bin.stable."1.95.0".rustfmt;
        }
      );
      devShells = forAllSystems (system: rec {
        default = (pkgsFor system).mkShell {
          packages = [
            self.packages.${system}.bun
            self.packages.${system}.rustfmt
          ];
          shellHook = "ln -sfn ${self.packages.${system}.bindings} result-core";
        };
        native = (pkgsFor system).mkShell {
          inputsFrom = [ default ];
          shellHook = ''
            ln -sfn ${self.packages.${system}.bindings} result-core
            ln -sfn ${self.packages.${system}.android} result-android
          '';
        };
      });
    };
}
