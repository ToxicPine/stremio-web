{
  lib,
  runCommand,
  kotlin,
  fetchurl,
  unzip,
  androidenv,
  bindings,
}:

let
  # Match the v2 plugin used by Expo SDK 58, including its exact Kotlin build.
  compiler = kotlin.overrideAttrs {
    version = "2.4.20";
    src = fetchurl {
      url = "https://github.com/JetBrains/kotlin/releases/download/v2.4.20/kotlin-compiler-2.4.20.zip";
      hash = "sha256-WenKdMeQTvLBIrEhFJN2c8zOaN6CCmY/DtZsz4eZ4Lc=";
    };
  };
  maven =
    path: hash:
    fetchurl {
      url = "https://repo.maven.apache.org/maven2/${path}";
      inherit hash;
    };
  plugin = maven "io/github/expo/expo-modules-v2-compiler-plugin/0.2.7-2.4.20/expo-modules-v2-compiler-plugin-0.2.7-2.4.20.jar" "sha256-INbpiWqPAoQ2rnoLrfiWOZYO/ZA7ouvupSTo5+OgrDc=";
  expo = maven "io/github/expo/expo-modules-v2-react/0.2.7/expo-modules-v2-react-0.2.7.aar" "sha256-ro8mu8a2Foo8qjo2dSzTtQAkf7wCoozqKD9kG/cGLqA=";
  kolibri = maven "io/github/expo/kolibri/kolibri-android/0.2.4/kolibri-android-0.2.4.aar" "sha256-v1J64A74Jppit3u5SVGPLoqM6xqU/pw8WkxSLVi9zbs=";
  runtime = maven "io/github/expo/kolibri/runtime/0.2.4/runtime-0.2.4.jar" "sha256-rfRW6xcLSYbkbsJDqqgj3lUQxyVJ9LEZhH83xuTKt5I=";
  jna = maven "net/java/dev/jna/jna/5.18.1/jna-5.18.1.jar" "sha256-JgxLHiKx254RDuRBxPE84RX4QfpIxB14dQmGIUs5VVc=";
  coroutines = maven "org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar" "sha256-XKF1s43zMf1kFVs1zYyuElH6nuNpcJs21C4KKIzM4/0=";
  platform =
    lib.head
      (androidenv.composeAndroidPackages {
        platformVersions = [ "37" ];
        buildToolsVersions = [ ];
        toolsVersion = null;
      }).platforms;
in
runCommand "stremio-core-expo-check"
  {
    nativeBuildInputs = [
      compiler
      unzip
    ];
  }
  ''
    unzip -p ${expo} classes.jar > expo.jar
    unzip -p ${kolibri} classes.jar > kolibri.jar
    androidJar=$(find ${platform}/libexec/android-sdk/platforms -name android.jar -print -quit)
    kotlinc ${bindings}/kotlin/org/stremio/core/generated/*.kt \
      ${../platform/android/src/main/java/org/stremio/core}/*.kt \
      -Xplugin=${plugin} \
      -cp expo.jar:kolibri.jar:${runtime}:${jna}:${coroutines}:$androidJar \
      -d $out
    # A successful ordinary compile alone would not prove the annotations ran.
    test -d $out/io/github/expo/modules/v2/hints
  ''
