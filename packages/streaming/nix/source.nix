{ lib }:
lib.cleanSourceWith {
  src = ../.;
  filter =
    path: type:
    let
      relative = lib.removePrefix (toString ../. + "/") (toString path);
    in
    lib.cleanSourceFilter path type
    && (
      relative == "rust"
      || lib.hasPrefix "rust/" relative
      || relative == "platform"
      || relative == "platform/android"
      || relative == "platform/android/tls.rs"
    )
    && !(builtins.elem (baseNameOf path) [
      "result-backend"
      "result-media"
      "result-android"
      "target"
      "node_modules"
    ]);
}
