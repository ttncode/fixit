# Releasing fixit

The rules come from the release standard (Keep a Changelog, SemVer, draft first). This file records how fixit applies them and what it skips.

## Release a version

1. On an up-to-date `main` with a clean tree: `bash scripts/bump-version.sh <version>`, then `cargo update --workspace --offline` to refresh `Cargo.lock`.
2. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [<version>] - <date>`, add a new empty `## [Unreleased]`, and update the links at the bottom.
3. Commit `chore(release): v<version>` through a pull request, and merge it.
4. Tag the merge and push it: `git tag -a v<version> -m "fixit <version>" origin/main`, then `git push origin v<version>`.
5. The tag builds a **draft** release with `fixit-setup-<version>.exe`, `fixit-<version>-windows-x64.zip`, a `.minisig` for each, and `SHA256SUMS.txt`. Install the draft's installer over the previous version and run the checklist in README.md "Development".
6. Publish: `gh release edit v<version> --draft=false --latest`.
7. On a PC still on the previous version, run **Check for updates** in the tray. It must offer, install and restart into the new version.

## Keys and secrets

- `MINISIGN_SECRET_KEY` (repository secret): the minisign secret key, created without a password (`minisign -G -W`) so CI can sign unattended. Its public half is `RELEASE_PUBLIC_KEY` in `src/update.rs`.
- Keep a copy of the secret key in your password manager. If it is lost, installed copies can never update themselves again: every user has to reinstall by hand.
- Never commit the secret key or paste it anywhere else.

## Skipped, and why

- **Authenticode signing.** It costs money or needs SignPath's OSS approval. The README and release notes tell users how to get past SmartScreen.
- **Background download.** The daily check only changes the tray item to **Install fixit <version>…**; nothing is downloaded until you choose it. The installer is small, but downloading without asking is avoided on purpose.
- **Custom dialog buttons.** "Install and restart / Release notes / Later" are a Yes/No message box with the release-notes link in its text; a custom dialog needs a comctl32 v6 manifest the app does not have yet.
- **Discussions.** Turned off for the repository, so the issue form has no Q&A link.
- **Immutable releases and private vulnerability reporting.** Repository settings that only the owner can turn on: Settings → General → Releases, and Settings → Security.
