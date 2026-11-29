{
  runCommand,
  curl,
  jq,
  backend,
}:
runCommand "stremio-streaming-backend-check"
  {
    nativeBuildInputs = [
      curl
      jq
    ];
    __darwinAllowLocalNetworking = true;
  }
  ''
    export STREMIO_DATA_DIR="$TMPDIR/data"
    export STREMIO_STREAMING_PORT=0
    ${backend}/bin/stremio-streaming > backend.log 2>&1 &
    backendPid=$!
    trap 'kill "$backendPid" 2>/dev/null || true; wait "$backendPid" 2>/dev/null || true' EXIT
    ready=0
    for attempt in $(seq 1 100); do
      endpoint=$(sed -n 's/^Streaming: //p' backend.log | head -n1)
      if test -n "$endpoint" && curl -fsS --max-time 1 "''${endpoint}settings" > settings.json 2>/dev/null; then ready=1; break; fi
      kill -0 "$backendPid" || { cat backend.log; exit 1; }
      sleep 0.1
    done
    test "$ready" = 1 || { cat backend.log; exit 1; }
    jq -e '.values.serverVersion | type == "string"' settings.json
    kill "$backendPid"
    wait "$backendPid"
    if curl -fsS --max-time 1 "''${endpoint}heartbeat" >/dev/null 2>&1; then
      echo 'Backend listener survived shutdown' >&2
      exit 1
    fi
    trap - EXIT
    touch $out
  ''
