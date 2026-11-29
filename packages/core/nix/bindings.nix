{
  callPackage,
  makeRustPlatform,
  rust-bin,
  wasm-bindgen-cli_0_2_121,
  coreSource,
  types,
}:

let
  # Match upstream's toolchain and wasm-bindgen version in Cargo.lock.
  toolchain = rust-bin.stable."1.95.0".minimal.override {
    targets = [ "wasm32-unknown-unknown" ];
  };
  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };
  src = callPackage ./source.nix { inherit coreSource; };
in
rustPlatform.buildRustPackage {
  pname = "stremio-core-wasm";
  version = "0.67.3";
  inherit src;

  cargoLock = {
    lockFile = ../rust/Cargo.lock;
    outputHashes."localsearch-0.1.0" = "sha256-wWmusHYmT7wtN+mgGvTMUbp0JXYsbpZRfb5qQfQLdlQ=";
  };
  nativeBuildInputs = [
    wasm-bindgen-cli_0_2_121
    rust-bin.stable."1.95.0".rustfmt
  ];
  doCheck = false;
  dontStrip = true;

  buildPhase = ''
    runHook preBuild
    rustfmt --config-path stremio-core-web/rustfmt.toml --check stremio-core-web/src/lib.rs
    cargo build --locked --offline --release -p stremio-core-bridge --lib \
      --target wasm32-unknown-unknown -j $NIX_BUILD_CORES
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    wasm-bindgen --target web --out-dir $out \
      target/wasm32-unknown-unknown/release/stremio_core_bridge.wasm
    ln -s ${types}/contract.ts $out/contract.ts
    runHook postInstall
  '';
}
