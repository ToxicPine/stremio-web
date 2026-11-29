{
  runCommand,
  kotlin,
  fetchurl,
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
  classpath = "${jna}:${coroutines}";
in
runCommand "stremio-core-android-check" { nativeBuildInputs = [ kotlin ]; } ''
  cp ${../tests/android/CoreSmoke.kt} CoreSmoke.kt
  kotlinc ${bindings}/kotlin/org/stremio/core/generated/*.kt CoreSmoke.kt \
    -cp ${classpath} -include-runtime -d smoke.jar
  kotlin -J-Djna.library.path=${bindings}/lib \
    -cp smoke.jar:${classpath} org.stremio.core.tests.CoreSmokeKt
  touch $out
''
