{
  lib,
  stdenv,
  callPackage,
  androidenv,
  llvmPackages,
  writeShellScript,
  makeRustPlatform,
  rust-bin,
  coreSource,
  kotlin,
}:

let
  abis = {
    arm64-v8a = "aarch64-linux-android";
    armeabi-v7a = "armv7-linux-androideabi";
    x86 = "i686-linux-android";
    x86_64 = "x86_64-linux-android";
  };
  targets = builtins.attrValues abis;
  toolchain = rust-bin.stable."1.95.0".minimal.override { inherit targets; };
  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };
  ndk =
    (androidenv.composeAndroidPackages {
      includeNDK = true;
      ndkVersions = [ "27.1.12297006" ];
      platformVersions = [ ];
      buildToolsVersions = [ ];
      toolsVersion = null;
    }).ndk-bundle;
  host = if stdenv.hostPlatform.isDarwin then "darwin-x86_64" else "linux-x86_64";
  llvm = "${ndk}/libexec/android-sdk/ndk-bundle/toolchains/llvm/prebuilt/${host}";
  # Use host-native LLVM with the NDK sysroot/runtime. Google's prebuilt clang
  # is x86-only on Linux; the same expression also works on ARM build hosts.
  linker =
    target:
    writeShellScript "${target}-linker" ''
      exec ${llvmPackages.clang-unwrapped}/bin/clang --target=${target}24 \
        --sysroot=${llvm}/sysroot -resource-dir=${llvm}/lib/clang/18 \
        -fuse-ld=${llvmPackages.lld}/bin/ld.lld -Wl,-z,max-page-size=16384 "$@"
    '';
in
rustPlatform.buildRustPackage {
  pname = "stremio-core-android";
  version = "0.67.3";
  src = callPackage ./source.nix { inherit coreSource; };
  cargoLock = {
    lockFile = ../rust/Cargo.lock;
    outputHashes."localsearch-0.1.0" = "sha256-wWmusHYmT7wtN+mgGvTMUbp0JXYsbpZRfb5qQfQLdlQ=";
  };
  CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = linker "aarch64-linux-android";
  CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER = linker "armv7a-linux-androideabi";
  CARGO_TARGET_I686_LINUX_ANDROID_LINKER = linker "i686-linux-android";
  CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = linker "x86_64-linux-android";
  doCheck = false;
  dontStrip = true;
  buildPhase = ''
    runHook preBuild
    ${lib.concatMapStringsSep "\n" (target: ''
      cargo build --locked --offline --release -p stremio-core-bridge --lib \
        --no-default-features --features native --target ${target} -j $NIX_BUILD_CORES
    '') targets}
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    ${lib.concatStringsSep "\n" (
      lib.mapAttrsToList (abi: target: ''
        mkdir -p $out/jniLibs/${abi}
        cp target/${target}/release/libstremio_core_bridge.so $out/jniLibs/${abi}/
      '') abis
    )}
    ln -s ${kotlin}/kotlin $out/kotlin
    ln -s ${kotlin}/contract.ts $out/contract.ts
    runHook postInstall
  '';
}
