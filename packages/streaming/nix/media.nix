{
  lib,
  stdenv,
  rustPlatform,
  pkg-config,
  ffmpeg-headless,
  uniffi-bindgen,
  clang,
  libclang,
  cmake,
}:
rustPlatform.buildRustPackage {
  pname = "stremio-streaming";
  version = "0.1.0";
  src = import ./source.nix { inherit lib; };
  cargoRoot = "rust";
  buildAndTestSubdir = "rust";
  cargoLock.lockFile = ../rust/Cargo.lock;
  buildNoDefaultFeatures = true;
  buildFeatures = [ "service" ];
  __darwinAllowLocalNetworking = true;
  cargoTestFlags = [ "--lib" ];
  nativeBuildInputs = [
    pkg-config
    clang
    uniffi-bindgen
    cmake
  ];
  buildInputs = [ ffmpeg-headless ];
  LIBCLANG_PATH = "${libclang.lib}/lib";
  dontStrip = true;
  preBuild = "export AWS_LC_SYS_USE_SYSTEM=0";
  installPhase = ''
    mkdir -p $out/lib $out/kotlin $out/bin
    cp target/${stdenv.hostPlatform.rust.rustcTarget}/release/stremio-streaming $out/bin/
    cp target/${stdenv.hostPlatform.rust.rustcTarget}/release/libstremio_streaming${stdenv.hostPlatform.extensions.sharedLibrary} $out/lib/
    cd rust
    uniffi-bindgen generate --library $out/lib/libstremio_streaming${stdenv.hostPlatform.extensions.sharedLibrary} \
      --language kotlin --out-dir $out/kotlin --no-format
  '';
}
