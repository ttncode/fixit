# Fix the Windows-only test failure Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: use kiln-implement to work this plan task by task. Steps use checkbox (`- [ ]`) syntax, and a checked box is a claim kiln re-checks rather than believes.

**Goal:** `default_matches_design_doc` passes whatever line endings the checkout uses, so PR #3's Windows CI run reaches the installer build.

**Architecture:** Normalize CRLF to LF in the file text the test reads, before comparing it with the LF string literal.

**Tech Stack:** Rust test only.

**Spec:** `.kiln/work/20261129-release-fixit-as-desktop-app-ci.2/brief.md`

## Global Constraints

- Test-only change; no production code changes.

## Risk flags

- none

## Review Focus

1. **A real mismatch still fails.** Normalizing must not hide a `DEFAULT` that differs from the doc. Pinned by mutating `DEFAULT` and seeing the test fail.

---

### Task 1: Line-ending-proof test

**Files:** Modify `src/config.rs` (test `default_matches_design_doc`)

**Acceptance:**
- The test passes on an LF and on a CRLF copy of `docs/design.md`.
- It still fails when `DEFAULT` differs from the doc.

**Verification:** `cargo test default_matches` on the repo (LF) → pass; on a scratch copy with CRLF `docs/design.md` → pass (was FAIL); with one word of `DEFAULT` changed → FAIL.
**Depends on:** none · **Size:** XS

- [ ] **Step 1:** The RED is the CRLF repro already run: FAIL at `src/config.rs:152:9`.
- [ ] **Step 2:** Change the assertion to compare against `include_str!("../docs/design.md").replace("\r\n", "\n")`.
- [ ] **Step 3:** Run the three checks. Expected: pass, pass, FAIL.
