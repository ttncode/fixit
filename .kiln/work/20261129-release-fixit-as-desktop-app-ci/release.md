# 20261129-release-fixit-as-desktop-app-ci — fixit 0.2.0 desktop release

## Change
- Added: a Windows installer that asks for your Gemini key, so fixit installs and works without `setx` or a sign-out, with its own icon, a Start menu entry and an uninstaller.

## Before release
- [x] `cargo test` passes (40 tests), run by `kiln verify` in this session (checked)
- [x] No migration and no database; the change reads `GEMINI_API_KEY` from `HKCU\Environment`, written by the installer, in src/rewrite.rs (checked)
- [x] `RegGetValueW` with these exact flags returns the value on this machine's Windows, tested with a throwaway key (checked)
- [ ] The pull request's CI run on windows-latest is green and its artifact holds `fixit-setup-0.2.0.exe` (confirm)
- [ ] The draft release passes the installer checklist in README.md "Development" (confirm)

## Release steps
1. Merge the pull request.
2. Tag the merge on `main` and push the tag: `git tag v0.2.0 origin/main` then `git push origin v0.2.0`. CI builds the draft release.
3. Download `fixit-setup-0.2.0.exe` from the draft and run the installer checklist.
4. Publish the draft on GitHub.

## After release
- [ ] The release page shows `fixit-setup-0.2.0.exe`, the zip and `SHA256SUMS.txt` (confirm)
- [ ] A fresh install on your PC fixes a sentence on the first hotkey press (confirm)

## Rollback
- Trigger: the installer fails, or fixit does not work after install.
- Steps: delete the release and the `v0.2.0` tag on GitHub; revert the merge commit; on any PC that installed it, uninstall fixit from Settings → Apps.
- Time: a few minutes on GitHub, plus one uninstall per PC (confirm)
- Nothing destructive: no data is migrated. The uninstaller keeps `%APPDATA%\fixit` and `GEMINI_API_KEY`.
