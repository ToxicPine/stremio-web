# Streaming

A native Rust torrent and media engine, with HTTP and Android adapters. There is
no upstream `server.js`, Node runtime, desktop service UI, or FFmpeg subprocess.
The torrent implementation is pinned `librqbit` 9.1.0; FFmpeg is linked in process.

- `rust/src/engine.rs`: torrent metadata, peer discovery, file selection and
  verified streaming reads. One engine owns each data directory.
- `rust/src/media.rs`: FFmpeg probing and packet-copy remuxing.
- `rust/src/http`: the playback API used by Stremio core. Shared by the native
  command and Android; HTTP is an adapter, not the engine's internal contract.
- `platform/android`: Expo Modules v2 → generated UniFFI/Kotlin → Rust. Blocking
  operations run on `Dispatchers.IO`. `start()` returns an ephemeral loopback URL;
  `stop()` closes the server and torrent session.
  Its URL includes a random per-start capability path, so knowing the port does
  not give another Android app access.
- `platform/web`: Vite capabilities, the same-origin `/streaming/` gateway, and
  explicit bundled/external launcher compositions.
- `nix`: host builds, four Android ABIs, and Kotlin/Expo integration checks.
- `tests/web` and `tests/android`: platform checks, matching core's layout.
  Rust HTTP contract tests live beside the transport in `rust/src/http/tests.rs`.

## Bundled or external

From the workspace root:

```sh
nix build .#web-bundled
./result/bin/stremio-web

nix build .#web-external
./result/bin/stremio-web

nix develop
bun run dev                 # external backend
bun run dev:bundled         # owns the native backend
```

One `bundledStreaming` Nix argument selects the native dependency, launcher and
Vite build mode. `streamingBuild()` injects a boolean into client and SSR builds;
consumers import `bundledStreaming` from `@stremio/streaming/capabilities`. This
supports removing server configuration in bundled builds without emitting a
metadata file. Direct Vite builds accept `STREMIO_STREAMING_MODE=external` or
`bundled`; other values fail configuration.
For manual builds, pair `bun run build:bundled` with `bun run start:bundled`, or
`bun run build:external` with `bun run start`. Nix composes the pair automatically.

The bundled launcher starts its own native process and stops/reaps it on exit.
It refuses an occupied backend port. `HOST`/`PORT` select the web listener,
which defaults to `127.0.0.1`. Expose it only through a trusted network or an
authenticated reverse proxy. The streaming gateway is part of that app's trust
boundary. Proxy destinations must resolve to public addresses, including after
redirects; loopback, private and link-local targets are denied.
`STREMIO_STREAMING_PORT` selects the loopback backend (default 11470), and
`STREMIO_DATA_DIR` selects its data directory. The gateway streams bodies and
ranges, removes browser credentials, and rewrites the advertised base URL to
`/streaming/`. An external native command accepts one explicit browser origin
through `STREMIO_WEB_ORIGIN`; arbitrary cross-origin access is denied.

## Supported playback contract

The adapter implements `/settings`, `/heartbeat`, torrent creation from hex
blobs or info hashes, torrent/file statistics, `/{hash}/{index}` (including `-1`
for automatic file selection), and the encoded HTTP header proxy. Torrent
streams support HEAD, single byte ranges, ETags and If-Range. Downloads verify
pieces and prioritize the reader's position. DHT and trackers provide peers;
local discovery, UPnP and casting are not started.
Incoming TCP and uTP use an ephemeral peer port. Settings are fixed by this
build: idempotent POSTs are acknowledged and unsupported changes return an
explicit validation error. No mutable service options are advertised.

This is not full legacy service parity. Unsupported routes return 501. There is
no HLS/transcoding, archive/NZB/FTP extraction, casting, or automatic disk-cache
eviction yet. Selected files continue downloading for the session and cached
files remain on disk; provision storage accordingly. The media FFI probes local
files and remuxes encoded audio/video without changing codecs. Android
`content://` resolution belongs in its platform adapter.

## Native builds and checks

```sh
nix build .#streaming
nix build .#streaming-android --out-link packages/streaming/result-android
nix develop .#native
bun check
bun lint
bun run fmt:check
bun test packages/streaming/tests
nix flake check ./packages/core
nix flake check ./packages/streaming
```

Android builds include the torrent engine, loopback API and static FFmpeg for
`arm64-v8a`, `armeabi-v7a`, `x86` and `x86_64`, API 24, with 16 KB ELF alignment.
FFmpeg programs, networking and hardware backends are disabled on Android;
networking is provided by Rust. Generated Kotlin and `jniLibs` stay in Nix
outputs linked at `result-android`, never copied into source control.

Host outputs cover macOS ARM64 and Linux ARM64/x86-64. Windows and Apple mobile
packaging are not supplied. The shared Rust API is independent of Expo.

The Rust integration test transfers a locally generated torrent between two
sessions and checks byte-range playback. Kotlin checks exercise native service
startup/shutdown and FFmpeg probe/remux/error propagation. Expo checks compile
the real module with SDK 58's annotation compiler. These checks do not substitute
for running an APK on a device.
