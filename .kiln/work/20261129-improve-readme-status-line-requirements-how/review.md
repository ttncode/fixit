# Review — 20261129-improve-readme-status-line-requirements-how

lenses: reviewer reported, blind-hunter reported, edge-case-hunter reported, verification-gap reported, intent-alignment reported, code-review-specialist reported, security-auditor reported, test-engineer reported

Learnings: none. The project keeps no learnings.
Bar: nothing lowers the bar.
Rules: no rule is routed to this change, so there is no checklist.

Scope — predicted 1 · actual 1

Suite after the fix pass: `kiln verify --phase full`, unit exit 0. The README is not compiled, so this is a regression check only.

## Triage log

Grade = severity × likelihood, set by me after checking each finding. Readers' own grades are disregarded.

| # | Reader(s) | Location | Finding | Verdict | Grade | Route |
|---|---|---|---|---|---|---|
| 1 | blind-hunter, reviewer, code-review-specialist, test-engineer | README.md:7 | "the Windows build compiles" overstates the evidence. Only `cargo check` ran, and no `.exe` was ever linked. | true | Important × Likely | fixed |
| 2 | intent-alignment, blind-hunter, reviewer, code-review-specialist | README.md, License | "you may read the code, but not reuse it" is a legal claim with no backing in the repo, and the license choice is the user's. GitHub's terms also allow viewing and forking. | true | Important × Likely | fixed |
| 3 | intent-alignment | README.md, before Setup | The brief says the reader learns "before Setup" that there is no license. It was only at the end. | true | Important × Likely | fixed |
| 4 | reviewer, code-review-specialist, edge-case-hunter, test-engineer | README.md:15 | `&lt;style&gt;` in a Mermaid label may show literally (plan Review Focus #1). | maybe-false: no renderer here | Minor × Possible | fixed (entity removed, so nothing needs checking) |
| 5 | edge-case-hunter, blind-hunter, intent-alignment, test-engineer, code-review-specialist | README.md:14-20 | The diagram leaves out the exits for nothing selected, window changed and hotkey still held. The terminal `Stop` hides that a message appears. | true; a simplification, and the line below covers errors | Minor × Likely | note |
| 6 | security-auditor, blind-hunter, intent-alignment, test-engineer | README.md:28 | "The free tier works" is not verified, and the data-use warning is only in Setup. | true | Minor × Likely | note |
| 7 | intent-alignment, reviewer | README.md:5 | "English as a second language" is inferred: design.md:7 says "learning English writing". | true | Minor × Likely | note |
| 8 | security-auditor | diagram | The request file in `%TEMP%` is not shown; the Development section mentions it. | true | Minor × Possible | note |
| 9 | blind-hunter | Requirements | Requirements does not say there is no prebuilt binary, or which linker to use. Setup step 1 covers the linker. | true; "no download" is now in the status line | Minor × Possible | note |
| 10 | blind-hunter, reviewer, code-review-specialist | README.md:27 vs :32 | Rust 1.85+ appears in both Requirements and Setup. | true | Minor × Unlikely | drop |
| 11 | blind-hunter | Status | Status gives no condition for leaving "early". | true | Minor × Possible | note |
| 12 | blind-hunter | README.md (outside the diff) | Other untested behaviour is stated as fact ("nothing is pasted", "Notepad opens", "2 seconds"). | true; the status line now covers all of them | Minor × Possible | deferred (pre-existing text) |
| 13 | blind-hunter | badges | The badges are static. | true; there is no CI or license to badge | Minor × Unlikely | drop |
| 14 | blind-hunter | Requirements | Support for Windows 11 and ARM64 is not stated. | true | Minor × Possible | note |
| 15 | blind-hunter | audience | It does not say whether non-English input works. | true | Minor × Unlikely | drop |
| 16 | blind-hunter | Mermaid | Mermaid does not render on crates.io. | false: fixit is not published there | — | drop |
| 17 | test-engineer, intent-alignment | v0.1.0 release notes | The release notes repeat "Windows build compiles". | true; outside the repo diff | Minor × Likely | deferred |

## Fixed

- fixed #1 status accuracy — README.md:7 now reads "the code type-checks for Windows (`cargo check`), but the `.exe` has not yet been built or run on Windows". Docs only: verified by grep against `.kiln/work/20261121-read-docs-design-md-build/release.md:8`.
- fixed #2 license wording — now "No license yet: the repository has no LICENSE file." That fact is verified: `LICENSE*` does not exist. The new line makes no legal claim.
- fixed #3 license before Setup — the status line ends "There is no [license](#license) yet."; the `## License` anchor exists.
- fixed #4 Mermaid entity — the label is now `fixit fix`. `grep -c '&lt;' README.md` returns 0.

## Rulings

- Ruling: docs-only fixes have no test that failed first. The README has no executable behaviour, so each fix is verified by grep against its source. Cost if wrong: a wording that still overstates, found by the next reader.
- Ruling: the status line adds "with no download". `gh release view v0.1.0` shows 0 assets. Cost if wrong: none, since it is verified.

## Deferred

- #12: hedge the pre-existing untested-behaviour lines in Behaviour and limits, or leave them to the global status line.
- #17: edit the v0.1.0 release notes on GitHub ("Windows build compiles" → "type-checks"). That is an external edit, so it is the user's.

## Declined to judge

- How GitHub actually renders the diagram and badges: no renderer here. The risky entity is gone.
- Whether the Gemini free tier is enough for daily use: it is an open item in docs/design.md.
