{
  description = "Headless streaming host and in-process Android FFmpeg bindings";
  inputs.core.url = "path:../core";
  inputs.nixpkgs.follows = "core/nixpkgs";
  outputs =
    {
      self,
      core,
      nixpkgs,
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
      packages = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
        in
        rec {
          default = backend;
          backend = media;
          media = pkgs.callPackage ./nix/media.nix { };
          android = pkgs.callPackage ./nix/android.nix { kotlin = media; };
        }
      );
      checks = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
        in
        {
          backend = pkgs.callPackage ./nix/backend-check.nix { backend = self.packages.${system}.backend; };
          expo = pkgs.callPackage (core + "/nix/expo-check.nix") {
            bindings = self.packages.${system}.media;
            moduleName = "streaming";
            bindingsPackage = "org/stremio/streaming/generated";
            moduleSources = ./platform/android/src/main/java/org/stremio/streaming;
          };
          media = pkgs.callPackage ./nix/media-check.nix { bindings = self.packages.${system}.media; };
        }
      );
    };
}
