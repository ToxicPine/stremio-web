{ bun2nix }:

# Bun v2 lockfiles keep the package records understood by bun2nix 2.1.2.
bun2nix.overrideAttrs (old: {
  postPatch = (old.postPatch or "") + ''
    substituteInPlace src/lib.rs \
      --replace-fail 'if lockfile.lockfile_version != 1 {' \
        'if !matches!(lockfile.lockfile_version, 1 | 2) {'
  '';
})
