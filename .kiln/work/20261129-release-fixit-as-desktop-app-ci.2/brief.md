# Brief — 20261129-release-fixit-as-desktop-app-ci.2

## What is asked

The CI run on PR #3 (run 46247124555) failed at **Test** on windows-latest, so the installer was never built:

```
thread 'config::tests::default_matches_design_doc' panicked at src\config.rs:152:9:
assertion failed: include_str!("../docs/design.md").contains(DEFAULT.trim_end())
test result: FAILED. 39 passed; 1 failed
```

Success: the same CI run passes on Windows and on Linux, so PR #3 builds the installer.

## What I found

- **Root cause:** the Windows runner checks files out with CRLF line endings (`core.autocrlf=true`). `include_str!` keeps the file's bytes as they are. rustc normalizes CRLF to LF inside the `DEFAULT` raw string literal. So on Windows the literal (LF) never matches the file (CRLF). The test asserts something only true on an LF checkout.
- **Reproduced locally:** in a scratch copy with `docs/design.md` converted to CRLF, the test fails with the same panic at `src/config.rs:152:9`.
- The app is unaffected: `DEFAULT` is written to the user's config as LF, and `toml` parses either line ending.
- The test came from work 20261121-read-docs-design-md-build and was never run on Windows before.

## Verdict on the feedback

Accepted. The test, not the code, is wrong for Windows.

## Past learnings

none relevant: the project keeps no learnings.

## Classification

**bounded**: one test line in `src/config.rs`.
