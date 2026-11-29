{
  runCommand,
  fetchurl,
  makeWrapper,
  bun,
}:

let
  source = fetchurl {
    url = "https://registry.npmjs.org/npm/-/npm-12.2.3.tgz";
    hash = "sha256-+gcR3VE/oThrutOWKiksuBNGHLV97fB9brfv523/6Jc=";
  };
in
# Expo Doctor uses npm to inspect the installed dependency tree. Run that CLI
# with Bun; package installation remains Bun's job and no Node.js is needed.
runCommand "npm-12.2.3" { nativeBuildInputs = [ makeWrapper ]; } ''
  mkdir -p $out/lib/npm $out/bin
  tar -xzf ${source} --strip-components=1 -C $out/lib/npm
  makeWrapper ${bun}/bin/bun $out/bin/npm --add-flags $out/lib/npm/bin/npm-cli.js
''
