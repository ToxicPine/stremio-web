{ runCommand, coreSource }:

runCommand "stremio-core-source" { } ''
  cp -R ${coreSource} $out
  chmod -R u+w $out
  rm -rf $out/stremio-core-web
  cp -R ${../rust} $out/stremio-core-web
  cp ${../rust/Cargo.lock} $out/Cargo.lock
  # In this assembled tree the contract joins upstream's workspace. Its own
  # workspace is used only by the independent type-generation derivation.
  substituteInPlace $out/stremio-core-web/contract/Cargo.toml \
    --replace-fail '[workspace]' ""
''
