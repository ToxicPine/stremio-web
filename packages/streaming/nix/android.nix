{
  lib,
  stdenv,
  androidenv,
  llvmPackages,
  writeShellScript,
  makeRustPlatform,
  rust-bin,
  ffmpeg-headless,
  kotlin,
  cmake,
}:
let
  abis = {
    arm64-v8a = {
      target = "aarch64-linux-android";
      clang = "aarch64-linux-android";
      arch = "aarch64";
    };
    armeabi-v7a = {
      target = "armv7-linux-androideabi";
      clang = "armv7a-linux-androideabi";
      arch = "arm";
    };
    x86 = {
      target = "i686-linux-android";
      clang = "i686-linux-android";
      arch = "x86";
    };
    x86_64 = {
      target = "x86_64-linux-android";
      clang = "x86_64-linux-android";
      arch = "x86_64";
    };
  };
  targets = map (spec: spec.target) (builtins.attrValues abis);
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
  cc =
    spec:
    writeShellScript "${spec.target}-clang" ''
      task_link_flags=(-fuse-ld=${llvmPackages.lld}/bin/ld.lld -Wl,-z,max-page-size=16384)
      for task_argument in "$@"; do
        case "$task_argument" in -c|-E|-S) task_link_flags=();; esac
      done
      task_resource=$(${llvmPackages.clang-unwrapped}/bin/clang -print-resource-dir)
      exec ${llvmPackages.clang-unwrapped}/bin/clang --target=${spec.clang}24 \
        -nobuiltininc -isystem "$task_resource/include" \
        --sysroot=${llvm}/sysroot -resource-dir=${llvm}/lib/clang/18 \
        "$@" "''${task_link_flags[@]}"
    '';
  media =
    spec:
    stdenv.mkDerivation {
      pname = "ffmpeg-android-${spec.target}";
      inherit (ffmpeg-headless) version src;
      nativeBuildInputs = [ llvmPackages.llvm ];
      dontConfigure = true;
      dontFixup = true;
      buildPhase = ''
        ./configure --prefix=$out --target-os=android --arch=${spec.arch} \
          --enable-cross-compile --cc=${cc spec} --host-cc=${stdenv.cc}/bin/cc \
          --ar=${llvmPackages.llvm}/bin/llvm-ar --nm=${llvmPackages.llvm}/bin/llvm-nm \
          --ranlib=${llvmPackages.llvm}/bin/llvm-ranlib --strip=${llvmPackages.llvm}/bin/llvm-strip \
          --disable-autodetect --disable-everything --disable-programs --disable-doc \
          --disable-shared --enable-static --enable-pic --disable-asm --disable-symver \
          --disable-avdevice --disable-avfilter --disable-swscale --disable-swresample \
          --enable-avcodec --enable-avformat --enable-protocol=file \
          --enable-demuxer=mov,matroska,mpegts,mp3,aac,wav,flac,ogg \
          --enable-muxer=mp4,matroska,mpegts,adts,wav,ogg \
          --enable-bsf=aac_adtstoasc,h264_mp4toannexb,hevc_mp4toannexb,vp9_superframe \
          --enable-parser=h264,hevc,aac,ac3,mpegaudio \
          --enable-decoder=h264,hevc,aac,ac3,eac3,mp3,flac,opus,vorbis,pcm_s16le \
          --enable-encoder=aac --disable-network --enable-small
        make -j$NIX_BUILD_CORES
      '';
      installPhase = ''
        make install
        # This build has no hardware backends. Do not ask bindgen to parse
        # unrelated platform SDK headers (or their 64-bit-only shims).
        rm -f $out/include/libavutil/hwcontext_*.h
        ${llvmPackages.llvm}/bin/llvm-nm --defined-only $out/lib/libavcodec.a > filters.txt
        for task_filter in aac_adtstoasc h264_mp4toannexb hevc_mp4toannexb vp9_superframe; do
          awk -v wanted="ff_''${task_filter}_bsf" '$NF == wanted { found=1 } END { exit !found }' filters.txt
        done
      '';
    };
  libraries = lib.mapAttrs (_: spec: media spec) abis;
in
rustPlatform.buildRustPackage {
  pname = "stremio-streaming-android";
  version = "0.1.0";
  src = import ./source.nix { inherit lib; };
  cargoRoot = "rust";
  buildAndTestSubdir = "rust";
  cargoLock.lockFile = ../rust/Cargo.lock;
  nativeBuildInputs = [
    llvmPackages.clang
    cmake
  ];
  LIBCLANG_PATH = "${llvmPackages.libclang.lib}/lib";
  doCheck = false;
  dontStrip = true;
  buildPhase = ''
    runHook preBuild
    export CARGO_TARGET_DIR="$PWD/target"
    cd rust
    ${lib.concatStringsSep "\n" (
      lib.mapAttrsToList (abi: spec: ''
        env AWS_LC_SYS_USE_SYSTEM=0 FFMPEG_DIR=${libraries.${abi}} PKG_CONFIG_ALLOW_CROSS=1 \
          CC_${lib.replaceStrings [ "-" ] [ "_" ] spec.target}=${cc spec} \
          AR_${lib.replaceStrings [ "-" ] [ "_" ] spec.target}=${llvmPackages.llvm}/bin/llvm-ar \
          CARGO_TARGET_${lib.toUpper (lib.replaceStrings [ "-" ] [ "_" ] spec.target)}_LINKER=${cc spec} \
          BINDGEN_EXTRA_CLANG_ARGS="--target=${spec.clang}24 --sysroot=${llvm}/sysroot -resource-dir=${llvm}/lib/clang/18" \
          cargo build --locked --offline --release --lib --no-default-features \
            --features static-media --target ${spec.target} -j$NIX_BUILD_CORES
      '') abis
    )}
    cd ..
    runHook postBuild
  '';
  installPhase = ''
    ${lib.concatStringsSep "\n" (
      lib.mapAttrsToList (abi: spec: ''
        mkdir -p $out/jniLibs/${abi}
        cp target/${spec.target}/release/libstremio_streaming.so $out/jniLibs/${abi}/
        ${llvmPackages.llvm}/bin/llvm-readelf -lW $out/jniLibs/${abi}/libstremio_streaming.so > layout-${abi}.txt
        awk '$1 == "LOAD" { seen=1; if ($NF != "0x4000" && $NF != "0x10000") bad=1 } END { exit bad || !seen }' layout-${abi}.txt
      '') abis
    )}
    ln -s ${kotlin}/kotlin $out/kotlin
  '';
}
