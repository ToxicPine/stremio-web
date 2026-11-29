{ makeRustPlatform, rust-bin }:

let
  toolchain = rust-bin.stable."1.95.0".minimal;
  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };
in
rustPlatform.buildRustPackage {
  pname = "stremio-core-types";
  version = "0.67.3";
  src = ../rust/contract;
  cargoLock = {
    lockFile = ../rust/contract/Cargo.lock;
  };
  buildNoDefaultFeatures = true;
  buildFeatures = [ "types" ];
  cargoBuildFlags = [
    "--bin"
    "core-types"
  ];
  doCheck = false;
  installPhase = ''
    mkdir -p $out
    find target -name core-types -type f -perm -100 -exec {} $out/contract.ts \;
  '';
}
