{
  description = "Stremio web and mobile development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    bun2nix.url = "github:nix-community/bun2nix";
    bun2nix.inputs.nixpkgs.follows = "nixpkgs";
    core.url = "path:./packages/core";
    core.inputs.nixpkgs.follows = "nixpkgs";
    streaming.url = "path:./packages/streaming";
    streaming.inputs.core.follows = "core";
    streaming.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    inputs@{
      self,
      nixpkgs,
      core,
      streaming,
      ...
    }:
    let
      forAllSystems = nixpkgs.lib.genAttrs [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      pkgsFor =
        system:
        import nixpkgs {
          inherit system;
          overlays = [
            core.inputs.rust-overlay.overlays.default
            core.overlays.default
          ];
          config = {
            allowUnfree = true;
            android_sdk.accept_license = true;
          };
        };
    in
    {
      overlays.default = core.overlays.default;
      checks = forAllSystems (
        system:
        core.checks.${system}
        // {
          streaming-expo = streaming.checks.${system}.expo;
          streaming-backend = streaming.checks.${system}.backend;
          streaming-media = streaming.checks.${system}.media;
        }
      );
      packages = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
        in
        {
          default = self.packages.${system}.web-bundled;
          streaming = streaming.packages.${system}.backend;
          streaming-media = streaming.packages.${system}.media;
          streaming-android = streaming.packages.${system}.android;
          web-external = pkgs.callPackage ./nix/app.nix {
            bundledStreaming = false;
            bun2nix = self.packages.${system}.bun2nix;
            stremio-core-web = core.packages.${system}.bindings;
            rustfmt = core.packages.${system}.rustfmt;
          };
          web-bundled = self.packages.${system}.web-external.override {
            bundledStreaming = true;
            streaming = self.packages.${system}.streaming;
          };
          stremio-core-web = core.packages.${system}.bindings;
          bun = pkgs.bun;
          bun2nix = import ./nix/bun2nix.nix { bun2nix = inputs.bun2nix.packages.${system}.default; };
          hermesc = pkgs.callPackage ./nix/hermes.nix { };
        }
      );
      devShells = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
          defaultShell = pkgs.mkShell {
            packages = [
              pkgs.bun
              pkgs.nixfmt
              self.packages.${system}.streaming
              self.packages.${system}.bun2nix
              core.packages.${system}.rustfmt
              (pkgs.callPackage ./nix/npm.nix { bun = pkgs.bun; })
            ];
            EXPO_NO_TELEMETRY = "1";
            env = pkgs.lib.optionalAttrs (system == "aarch64-linux") {
              REACT_NATIVE_OVERRIDE_HERMES_DIR = self.packages.${system}.hermesc;
            };
            shellHook = ''
              ln -sfn ${core.packages.${system}.bindings} packages/core/result-core
            ''
            + pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
              export LD_LIBRARY_PATH="${
                pkgs.lib.makeLibraryPath [ pkgs.stdenv.cc.cc.lib ]
              }''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
            '';
          };
        in
        {
          default = defaultShell;
          native = import ./nix/native-shell.nix {
            inherit pkgs system defaultShell;
            coreAndroid = core.packages.${system}.android;
            streamingAndroid = self.packages.${system}.streaming-android;
          };
        }
      );
    };
}
