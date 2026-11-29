{
  lib,
  stdenvNoCC,
  bun,
  bun2nix,
  rustfmt,
  stremio-core-web,
}:

stdenvNoCC.mkDerivation {
  pname = "stremio-web-extra";
  version = "0.1.0";
  src = lib.cleanSourceWith {
    src = lib.cleanSource ../.;
    filter =
      path: type:
      !(builtins.elem (baseNameOf path) [
        "node_modules"
        "dist"
        "target"
        ".tanstack"
        "result-core"
        "result-android"
        "result"
      ]);
  };

  nativeBuildInputs = [
    bun
    bun2nix
    bun2nix.hook
    rustfmt
  ];
  bunDeps = bun2nix.fetchBunDeps {
    bunNix = ./dependencies.nix;
    overrides = bun2nix.patchedDependenciesToOverrides {
      patchedDependencies =
        lib.mapAttrs (_: path: ../. + "/${path}")
          (lib.importJSON ../package.json).patchedDependencies;
    };
  };
  bunInstallFlags = [
    "--frozen-lockfile"
    "--linker=hoisted"
    "--backend=copyfile"
  ];
  dontRunLifecycleScripts = true;
  preBuild = "ln -sfn ${stremio-core-web} packages/core/result-core";

  buildPhase = ''
    runHook preBuild
    bun run verify
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/apps/web $out/apps/mobile $out/packages
    cp -R apps/web/dist apps/web/package.json $out/apps/web/
    cp apps/mobile/package.json $out/apps/mobile/
    cp -R packages/core $out/packages/
    cp -R node_modules package.json tsconfig.base.json $out/
    runHook postInstall
  '';
}
