{
  runCommand,
  kotlin,
  fetchurl,
  ffmpeg-headless,
  bindings,
}:
let
  jna = fetchurl {
    url = "https://repo.maven.apache.org/maven2/net/java/dev/jna/jna/5.18.1/jna-5.18.1.jar";
    hash = "sha256-JgxLHiKx254RDuRBxPE84RX4QfpIxB14dQmGIUs5VVc=";
  };
  coroutines = fetchurl {
    url = "https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar";
    hash = "sha256-XKF1s43zMf1kFVs1zYyuElH6nuNpcJs21C4KKIzM4/0=";
  };
in
runCommand "stremio-streaming-media-check"
  {
    nativeBuildInputs = [
      kotlin
      ffmpeg-headless
    ];
    __darwinAllowLocalNetworking = true;
  }
  ''
    ffmpeg -v error -f lavfi -i sine=frequency=440:duration=1 -c:a aac input.m4a
    ffmpeg -v error -i input.m4a -c copy -f adts input.aac
    cp ${../tests/android/MediaSmoke.kt} MediaSmoke.kt
    kotlinc ${bindings}/kotlin/org/stremio/streaming/generated/*.kt MediaSmoke.kt \
      -cp ${jna}:${coroutines} -include-runtime -d smoke.jar
    kotlin -J-Djna.library.path=${bindings}/lib -cp smoke.jar:${jna}:${coroutines} \
      org.stremio.streaming.tests.MediaSmokeKt "$PWD/input.m4a" "$PWD/output.mkv" "$PWD/streaming" "$PWD/input.aac" "$PWD/output.mp4"
    touch $out
  ''
