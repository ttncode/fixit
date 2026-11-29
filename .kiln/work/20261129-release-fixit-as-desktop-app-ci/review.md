# Review — 20261129-release-fixit-as-desktop-app-ci

lenses: reviewer reported, blind-hunter reported, edge-case-hunter reported, verification-gap reported, intent-alignment reported, code-review-specialist reported, security-auditor reported, test-engineer reported

Learnings: none. The project keeps no learnings.
Bar: nothing lowers the bar. Cargo.lock was not scanned (lock file).
Rules: no rule is routed to this change, so there is no checklist.

Scope — predicted 14 · actual 14

Suite after the fix pass: `kiln verify --phase full`, unit exit 0, 40 tests. The Windows check is clean. The MSVC build, ISCC and packaging are proven only by the PR's CI run.

## Triage log

Grade = severity × likelihood, set by me after checking each finding. Readers' own grades are disregarded.

| # | Reader(s) | Location | Finding | Verdict | Grade | Route |
|---|---|---|---|---|---|---|
| 1 | reviewer, blind-hunter, edge-case-hunter, code-review-specialist | src/rewrite.rs `registry_key` | `RRF_RT_REG_SZ \| RRF_RT_REG_EXPAND_SZ` without `RRF_NOEXPAND` returns ERROR_INVALID_PARAMETER, so the key is never read. | **false.** Run on this machine's real Windows through PowerShell P/Invoke against a throwaway `HKCU\Software\fixit-flagtest` key: that exact flag set returned `rc=0` for a REG_SZ value (8 bytes) and for a REG_EXPAND_SZ value (24 bytes, expanded; 26 unexpanded with NOEXPAND). The readers cite Wine's check; Windows does not apply it. The key was removed afterwards. | — | dropped |
| 2 | security-auditor, blind-hunter, edge-case-hunter, code-review-specialist, reviewer | .github/workflows/release.yml | The write token (`contents: write`, `GH_TOKEN` in the job env, persisted checkout credentials) reaches every build step, including dependency build scripts and the unpinned choco install, on pull requests too. | true | Important × Possible | fixed |
| 3 | verification-gap, test-engineer, blind-hunter, edge-case-hunter | release.yml | The CHANGELOG section check runs only at tag time, so a missing section is found after the tag is pushed. | true | Important × Possible | fixed |
| 4 | edge-case-hunter | release.yml Package | `Get-ChildItem dist` streams while `Set-Content` creates `SHA256SUMS.txt`, so the sums file can list itself. | maybe-false: depends on PowerShell enumeration timing | Minor × Possible | fixed (same edit as #2) |
| 5 | edge-case-hunter | release.yml tag check | `TrimStart('v')` lets `vv0.2.0` pass. | true | Minor × Unlikely | fixed (same edit as #2) |
| 6 | verification-gap, test-engineer, blind-hunter, intent-alignment | README / design.md checklist | There are no manual checks for the installer (fresh install, empty key, upgrade, startup, uninstall, icon) or for a key changed while fixit runs, the headline 0.2.0 behaviour. | true | Important × Likely | fixed |
| 7 | test-engineer | CI | No installer smoke test (silent install and uninstall) runs on the runner. | true | Important × Possible | discuss |
| 8 | test-engineer, edge-case-hunter | registry_key | A size change between the two calls (ERROR_MORE_DATA) returns `None` and falls back to the environment. | true; needs a write during microseconds | Minor × Unlikely | note |
| 9 | test-engineer | pick_key | `\0` and `\t` inside the key are not refused. | true; NUL cannot survive in a REG_SZ read, and a tab cannot start a header line | Minor × Unlikely | drop |
| 10 | blind-hunter, intent-alignment, reviewer | installer `[Tasks]` vs README | The startup task is ticked by default, but the README says "Tick … if you want it". | true | Minor × Likely | note |
| 11 | blind-hunter, reviewer | installer | Unticking startup on an upgrade leaves an existing Run value. | true | Minor × Possible | note |
| 12 | blind-hunter | installer | No `MinVersion=10.0.17134`. | true | Minor × Unlikely | note |
| 13 | blind-hunter | installer `PrepareToInstall` | `taskkill /F` can stop a one-shot rewrite mid-way and leave a ghost tray icon. | true | Minor × Unlikely | note |
| 14 | blind-hunter | installer | A silent upgrade does not restart fixit. | true | Minor × Unlikely | note |
| 15 | edge-case-hunter | installer uninstall | Deletes the `fixit` Run value whatever exe it points to. | true | Minor × Unlikely | note |
| 16 | edge-case-hunter | installer comment | "NextButtonClick also runs on Back" is wrong: Back calls BackButtonClick. | true; the code is correct | Minor × Likely | note |
| 17 | security-auditor, blind-hunter, code-review-specialist, edge-case-hunter | release.yml | Actions and the choco Inno Setup version are unpinned, and the ISCC path is hard-coded to "Inno Setup 6". | true; the same as Chord's working pipeline; now runs without a write token | Minor × Possible | note |
| 18 | blind-hunter, edge-case-hunter | release.yml | Re-running a tag job fails once the draft exists. | true | Minor × Possible | note |
| 19 | blind-hunter | release.yml | No cargo cache and no concurrency group. | true | Minor × Likely | note |
| 20 | blind-hunter, reviewer, code-review-specialist | src/tray.rs `app_icon` | `LoadIconW` loads 32 px and the tray scales it down, which can look blurry. | true; cosmetic | Minor × Likely | note |
| 21 | test-engineer, blind-hunter | CI | Nothing checks that the MSVC exe embeds the icon. | true | Minor × Possible | note (checklist item added) |
| 22 | blind-hunter | zip / installer | The bundled README links to `docs/`, which is not shipped. | true | Minor × Likely | note |
| 23 | blind-hunter, security-auditor | README | No instructions to verify `SHA256SUMS.txt`; no provenance attestation. | true | Minor × Possible | note |
| 24 | blind-hunter, code-review-specialist | LICENSE vs `.iss` | Holder `iam-truongtrungnghia` vs publisher `ttncode`. | true; Chord uses the same pair | — | note |
| 25 | blind-hunter | README / uninstaller | No command to remove the kept key (`reg delete HKCU\Environment /v GEMINI_API_KEY`). | true | Minor × Possible | note |
| 26 | blind-hunter | CHANGELOG | `GEMINI_MODEL` is still read only at start, and the registry key now beats a per-process key; neither is in the CHANGELOG. | true; the README states the model part | Minor × Possible | note |
| 27 | security-auditor | key storage | The key is plaintext in `HKCU\Environment`. | true; same as `setx`; not a regression | Minor × Unlikely | note |
| 28 | blind-hunter | docs/design.md | Not updated (key source, stack, checklist). | true; the design record is outside this work | Minor × Likely | deferred |
| 29 | intent-alignment | intent | The expectations live on a real PC; the automated tests cover `pick_key` only. | true; stated in the brief | Important × Likely | discuss |
| 30 | code-review-specialist | CHANGELOG | "CI release" is in the spec's Added list but not in the CHANGELOG. | true; not user-facing | Minor × Unlikely | drop |
| 31 | reviewer, code-review-specialist | make-icon.py | The docstring says "key"; the spec says square and polygon, but a line is drawn. | true | Minor × Unlikely | drop |

## Fixed

- fixed #2 CI token scope — split into a `build` job (top-level `contents: read`, `persist-credentials: false`, no `GH_TOKEN`) and a tag-only `release` job (`contents: write`) that runs no project code: it downloads the artifacts and runs `gh release create`. Verified by parsing the YAML: the top level is read, the release job is write and gated by `startsWith(github.ref, 'refs/tags/')`, and the build env has no `GH_TOKEN`. The CI run on the PR is the runtime check.
- fixed #3 CHANGELOG check on every run — the "Read the release notes" step now runs in `build` on every event, before the build, and hands `notes.md` to the release job as an artifact.
- fixed #4 sums file listing itself — `$files = @(Get-ChildItem dist)` is collected before `Set-Content` creates the sums file.
- fixed #5 tag check — compares `$env:REF_NAME` with `"v$env:VERSION"` exactly.
- fixed #6 checklist — README "Also check" gains the key-change item and an 8-item installer block for the draft release.

## Rulings

- Ruling: the CI fixes are verified by YAML parsing and the PR's CI run, not by a test that failed first; Actions cannot run here. Cost if wrong: the PR run fails and is fixed before merge.
- Ruling: #1 is dropped on a run against real Windows, not on argument. Four readers agreed, so the evidence is recorded in full above. Cost if wrong: the first hotkey after a fresh install says "GEMINI_API_KEY is not set". The new checklist item "first hotkey press works without signing out" covers it.
- Ruling: the spec said one job with the artifact uploaded on pull requests only. The fix pass makes two jobs and uploads on every event, because the release job needs the artifact. Cost if wrong: none, since the PR artifact is unchanged.

## Discuss (for the gate)

- #7: a silent install and uninstall smoke test on the CI runner would exercise the installer before any person does. It is not in the spec. Recommended as the next work.
- #29: the release's real-PC behaviour rests on your one check of the draft release, using the README's installer checklist.

## Deferred

- #28: update docs/design.md (key source, installer, embed-resource) to match 0.2.0.

## Declined to judge

- Whether choco's current Inno Setup is 6.3+ (needed for `x64compatible`) and installs to "Inno Setup 6": the PR's CI run shows it.
- How the icon looks in the tray at 16 px on a real display.
