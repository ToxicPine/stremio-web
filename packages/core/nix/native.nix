{
  stdenv,
  callPackage,
  makeRustPlatform,
  rust-bin,
  uniffi-bindgen,
  coreSource,
  types,
}:

let
  toolchain = rust-bin.stable."1.95.0".minimal;
  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };
in
rustPlatform.buildRustPackage {
  pname = "stremio-core-kotlin";
  version = "0.67.3";
  src = callPackage ./source.nix { inherit coreSource; };
  cargoLock = {
    lockFile = ../rust/Cargo.lock;
    outputHashes."localsearch-0.1.0" = "sha256-wWmusHYmT7wtN+mgGvTMUbp0JXYsbpZRfb5qQfQLdlQ=";
  };
  nativeBuildInputs = [ uniffi-bindgen ];
  cargoBuildFlags = [
    "-p"
    "stremio-core-bridge"
    "--lib"
  ];
  buildNoDefaultFeatures = true;
  buildFeatures = [ "native" ];
  cargoTestFlags = [
    "-p"
    "stremio-core-bridge"
    "--lib"
  ];
  dontStrip = true;
  installPhase = ''
    runHook preInstall
    mkdir -p $out/lib $out/kotlin
    cp target/${stdenv.hostPlatform.rust.rustcTarget}/release/libstremio_core_bridge${stdenv.hostPlatform.extensions.sharedLibrary} $out/lib/
    uniffi-bindgen generate --library $out/lib/libstremio_core_bridge${stdenv.hostPlatform.extensions.sharedLibrary} \
      --language kotlin --out-dir $out/kotlin --no-format
    ln -s ${types}/contract.ts $out/contract.ts
    runHook postInstall
  '';
}
