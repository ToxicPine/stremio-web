{
  bun,
  stdenv,
  inputs,
}:

let
  sources = {
    aarch64-darwin = inputs.bun-darwin-aarch64;
    aarch64-linux = inputs.bun-linux-aarch64;
    x86_64-linux = inputs.bun-linux-x64-baseline;
  };
in
bun.overrideAttrs {
  version = "canary";
  src = sources.${stdenv.hostPlatform.system};

  # Flake file inputs have no .zip suffix for the default unpacker to detect.
  unpackCmd = ''unzip "$curSrc"'';
}
