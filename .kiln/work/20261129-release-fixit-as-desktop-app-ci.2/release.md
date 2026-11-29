# 20261129-release-fixit-as-desktop-app-ci.2 — Windows-only test failure

## Change
- Fixed: a unit test that failed only on Windows checkouts (CRLF line endings), which stopped CI before it built the installer.

## Before release
- [x] The change is test code in `src/config.rs` only: no app behaviour, no migration, no configuration value (checked)
- [x] The test passes on LF and on a CRLF copy, and still fails on a changed `DEFAULT` (checked)
- [ ] The PR's windows-latest CI run is green and builds `fixit-setup-0.2.0.exe` (confirm)

## Release steps
1. Push to the PR branch; it updates PR #3. It ships with that PR.

## After release
- [ ] PR #3's CI run passes the Test step on Windows (confirm)

## Rollback
- Trigger: the test hides a real mismatch between `DEFAULT` and the design doc.
- Steps: revert this commit on the PR branch.
- Time: one revert (confirm)
- Nothing destructive: test code only.
