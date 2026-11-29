# 20261129-improve-readme-status-line-requirements-how — README front door

## Change
- Changed: the README now says up front that fixit has not yet run on Windows and has no license, lists what it needs, and shows how a rewrite works.

## Before release
- [x] The change is `README.md` only: no code, no migration, no configuration value (checked)
- [x] `cargo test` passes, run by `kiln verify` in this session (checked)
- [ ] The diagram and badges render on the PR page (confirm)

## Release steps
1. Merge the pull request. GitHub shows the new README on the repository page at once.

## After release
- [ ] The repository page shows the status line, the diagram and the License section (confirm)

## Rollback
- Trigger: the README renders wrongly or states something untrue.
- Steps: revert the merge commit of this pull request on GitHub.
- Time: one revert, a few minutes (confirm)
- Nothing destructive: the change touches only `README.md`.
