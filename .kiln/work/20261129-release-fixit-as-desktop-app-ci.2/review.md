# Review — 20261129-release-fixit-as-desktop-app-ci.2

lenses: reviewer reported, blind-hunter reported, edge-case-hunter reported, verification-gap reported, intent-alignment reported, code-review-specialist reported, security-auditor reported, test-engineer reported

Learnings: none. The project keeps no learnings.
Bar: nothing lowers the bar.
Rules: no rule is routed to this change, so there is no checklist.

Scope — predicted 1 · actual 1

Suite: `kiln verify --phase full`, unit exit 0. The ledger records the checks: an LF checkout passes; a scratch copy with CRLF `docs/design.md` passes where it failed before at `src/config.rs:152:9`; a one-word mutation of `DEFAULT` still fails.

## Triage log

| # | Reader(s) | Location | Finding | Verdict | Grade | Route |
|---|---|---|---|---|---|---|
| 1 | blind-hunter, intent-alignment, reviewer | repo | A `.gitattributes` (`docs/design.md text eol=lf`) would fix the checkout itself; the repo has no line-ending policy. | true; the test fix is the chosen scope, since the test's assumption was what was wrong | Minor × Possible | note |
| 2 | blind-hunter, intent-alignment, test-engineer, verification-gap | src/config.rs:153 | The CRLF branch runs only on a CRLF checkout; no CRLF fixture is in the diff. | true; this PR's windows-latest run exercises it, and the local CRLF repro is in the ledger | Minor × Likely | note |
| 3 | blind-hunter, intent-alignment | src/config.rs:153 | A lone `\r` is not normalized. | false: the doc has none, and git's autocrlf writes CRLF pairs only | — | drop |
| 4 | test-engineer | src/config.rs | No test that `parse` accepts a CRLF config file (the brief's claim). | true; not introduced here | Minor × Possible | note |
| 5 | reviewer | src/config.rs:153 | `design` could be named `design_doc`. | true | Minor × Unlikely | drop |
| 6 | reviewer | src/config.rs:154 | `contains` is a substring check. | true; not introduced here | Minor × Unlikely | drop |
| 7 | reviewer | record | Confirm the CRLF and mutation checks ran. | confirmed in the ledger: LF pass, CRLF pass, mutation FAIL | — | answered |
| 8 | blind-hunter | diff | No CHANGELOG note. | true; a test-only change is not user-facing | — | drop |
| 9 | security-auditor | src/rewrite.rs, src/json.rs, release.yml | Selection left in `%TEMP%` if fixit dies mid-request; no JSON depth limit; actions and choco unpinned; plaintext key; no password-field guard; no `cargo audit`; no `maxOutputTokens`. | true; none touched by this diff | Minor × Possible (max) | deferred |

## Fixed

None: no finding graded fix-now.

## Deferred

- #9: security hardening of existing code (body over stdin, JSON depth cap, SHA-pinned actions, a `cargo audit` step). Belongs in its own work.

## Declined to judge

- Whether the whole Windows CI run passes after this fix: the run after the push shows it.
