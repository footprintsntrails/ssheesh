# Releasing (for the maintainer)

Releases are built by GitHub Actions ([`release.yml`](../.github/workflows/release.yml)) for Windows, macOS (Apple silicon) and Linux, signed for the updater, and published on the Releases page. Installed copies of 1.x find them through `update-v1.json` in the `channel-stable` release; SSHeesh 0.10 finds them through `latest.json` in the release GitHub marks "latest".

## Cut a release

1. Add a `## 1.2.3 …` section to [`CHANGELOG.md`](../CHANGELOG.md): the release's notes are taken from it and put into [`.github/release-notes-1.md`](../.github/release-notes-1.md).
2. Tag the commit and push the tag:

   ```bash
   git tag v1.2.3
   git push origin v1.2.3
   ```

The tag gives the version: there is nothing to bump by hand (`desktop/app/Cargo.toml` says `1.0.0-canary` between releases, and the build puts the tag's version in). A tag like `v1.2.3-rc.1` is a release candidate: it updates only copies on the release-candidate channel and never reaches 0.10.

The workflow can also be run by hand from the Actions tab for a tag that already exists. Every release waits for the `release` environment's reviewer (Settings → Environments → release) before it's signed and published.

## The update signing key

The updater only installs files signed with the project's private key, the same key 0.10 trusts. Its public half is `RELEASE_PUBLIC_KEY` in `desktop/app/src/update/channel.rs` and `desktop/release/src/main.rs`; the private half is in two repository secrets:

| Secret | Value |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | contents of the private key file |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | its password |

The names say Tauri because 0.10 was built with it; 1.x reads the same key.

**Keep a copy of both somewhere safe** (a password manager). If the key is lost, apps already installed can't verify new updates and everyone has to reinstall by hand.

Never commit the private key.

## Free GitHub Actions minutes

Public repositories get Actions for free. If the repository is ever made private, macOS minutes count 10× against the monthly quota.
