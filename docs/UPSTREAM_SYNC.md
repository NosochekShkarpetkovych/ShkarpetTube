# Safe upstream source synchronization

ShkarpetTube is a fork of [Avaneesh-Inamdar/Stream-Tube-Desktop](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop), but it has its own product identity, feature branch and desktop release channel.

The updater must only download ShkarpetTube binaries from this repository. Upstream synchronization is a separate, reviewed source-code operation. Never use an upstream release installer, portable archive or prebuilt binary as a ShkarpetTube update.

## Snapshot checked on 18 December 2026

- ShkarpetTube `main`: `1b608cb4e41e2c9e9d8d9a8d1beef146a583c6cb`.
- Upstream `main`: `0d2435f680fdab078aab4e2c4e7e40e348a2b82d`.
- GitHub's compare endpoint reported the upstream `main` SHA as the merge base of these two branch tips. Thus the upstream main history visible at this snapshot was already contained in the fork's main history; there were no upstream-only commits waiting to be ported.
- The working PR branch `ChatGPT-RustTube` is ahead of the fork's main with ShkarpetTube-specific work. Keep it isolated until its Windows Build/Test checks pass and the maintainer explicitly decides to merge it.

Re-run this ancestry check before every synchronization; do not rely on this historical snapshot.

## One-time local remote setup

From a local clone, inspect existing remotes first:

```sh
git remote -v
```

Add the upstream remote only if it is not already present:

```sh
git remote add upstream https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop.git
git fetch origin
git fetch upstream main
```

Compare branch ancestry and list upstream-only changes:

```sh
git merge-base origin/main upstream/main
git log --left-right --cherry-pick --oneline origin/main...upstream/main
git diff --stat "$(git merge-base origin/main upstream/main)"..upstream/main
```

In the `--left-right` output, `>` marks commits unique to upstream and `<` marks commits unique to the fork. Review the full diff and the dependency chain; a commit that looks isolated may rely on earlier upstream changes.

## Porting source changes

1. Start from the active ShkarpetTube work branch, not from `main`:

   ```sh
   git switch ChatGPT-RustTube
   git switch -c upstream-sync/YYYY-MM-DD
   ```

2. Select only the upstream source commits that are relevant to ShkarpetTube. Read each commit and its surrounding code before applying it.
3. Cherry-pick source commits in dependency order, recording the original SHA with `-x`:

   ```sh
   git cherry-pick -x <upstream-source-commit>
   ```

4. Resolve conflicts in favor of ShkarpetTube's intended behavior and branding, not mechanically in favor of either side.
5. Do not merge an upstream release tag or copy its built artifacts. Do not blindly copy upstream release workflows, release credentials, package metadata, app identity or updater configuration.
6. Review every changed file touching the compatibility boundaries below. Add tests for the ported behavior.
7. Include the complete `HANDOFF.md` update in the same commit as each source/configuration batch.
8. Require Windows Build and Windows Test to pass. Linux Build is an additional platform check. Do not merge PR #2 or modify `main` as part of this procedure.

## Fork-owned release and identity boundaries

These are deliberate ShkarpetTube choices. Upstream changes to them require an explicit porting decision:

- `src/updater.rs`: release API, allowed asset origin and Releases page must remain `NosochekShkarpetkovych/ShkarpetTube`. Parent-project and unrelated assets must be rejected.
- `.github/workflows/release.yml`: releases are created in `${{ github.repository }}`; retain the fork's SHA-256 checksum generation and GitHub build-provenance attestation.
- `README.md`, `userscript/stream-tube.user.js`, installer publisher/support/update links, Linux package metadata and visible UI strings use ShkarpetTube branding. The userscript's old `@namespace` is retained as an update-identity key; do not change it casually.
- The upstream Android code and APK are a separate track. Keep the README's explicit upstream label until ShkarpetTube has reviewed, branded, signed and published its own Android build.

## Compatibility identifiers that must not be renamed casually

The following names still connect existing installations, links, files or settings. Branding changes must not break them:

- Windows executable and Linux binary: `streamtube.exe` / `streamtube`.
- Browser URL scheme and Linux MIME handler: `streamtube:`.
- Linux desktop entry, startup class, AppStream component ID and package identity: `streamtube.desktop`, `streamtube`, and `io.github.avaneesh_inamdar.StreamTube`.
- Existing data locations and database: `%APPDATA%\\StreamTube\\streamtube.db`, `~/.local/share/StreamTube/streamtube.db`, the legacy `Stream Tube` directory and old Ferrotube migration.
- Existing `STREAMTUBE_*` environment variables, portable marker and test/profile paths.
- Existing Pictures/Stream Tube screenshot folder and exported user data paths.

Before changing one of these, implement an explicit migration that preserves existing files/settings and test both fresh and upgraded installations. Merely renaming a constant is not a migration.

## Release validation

Before a ShkarpetTube release is published:

- Confirm the updater points only to this repository and the release tag matches `Cargo.toml`.
- Confirm the Windows installer and portable archive, Linux tarball, AppImage and any separately approved Android artifact have the intended ShkarpetTube filenames/ownership.
- Confirm every released file has a SHA-256 digest and a GitHub provenance attestation.
- Verify the attestation against this repository and the exact Release workflow before distribution. The current in-app updater checks the GitHub asset SHA-256 digest; it does **not** independently verify Sigstore provenance.
- Keep release creation and publication under the ShkarpetTube repository's own workflow and maintainer approval.
