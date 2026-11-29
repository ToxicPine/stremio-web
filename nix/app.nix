{
  lib,
  stdenvNoCC,
  bun,
  bun2nix,
  rustfmt,
  stremio-core-web,
  makeWrapper,
  nixfmt,
  bundledStreaming ? false,
  streaming ? null,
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
        "result-backend"
        "result-media"
        "result"
      ]);
  };

  nativeBuildInputs = [
    bun
    bun2nix
    bun2nix.hook
    rustfmt
    makeWrapper
    nixfmt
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
  STREMIO_STREAMING_MODE = if bundledStreaming then "bundled" else "external";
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
    mkdir -p $out/packages/streaming/platform
    cp -R packages/streaming/platform/web $out/packages/streaming/platform/
    cp -R node_modules package.json tsconfig.base.json $out/
    makeWrapper ${bun}/bin/bun $out/bin/stremio-web \
      --add-flags "$out/packages/streaming/platform/web/${
        if bundledStreaming then "bundled" else "external"
      }.ts start" \
      ${lib.optionalString bundledStreaming "--set STREMIO_STREAMING_COMMAND ${streaming}/bin/stremio-streaming"}
    runHook postInstall
  '';
}
