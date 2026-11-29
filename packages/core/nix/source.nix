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
  # The bundled web host mounts streaming below /streaming/. Keep that prefix
  # when creating torrents and applying add-on request headers.
  substituteInPlace $out/src/types/streaming_server/request.rs \
    --replace-fail '.join("/create")' '.join("create")'
  substituteInPlace $out/src/types/resource/stream.rs \
    --replace-fail '"proxy/{query}/{url_path}",' \
      '"{base_path}/proxy/{query}/{url_path}", base_path = streaming_server_url.path().trim_end_matches("/"),'
''
