# README front door Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: use kiln-implement to work this plan task by task. Steps use checkbox (`- [ ]`) syntax, and a checked box is a claim kiln re-checks rather than believes.

**Goal:** Tell a README reader, before Setup, that fixit is untested on Windows, what it needs, how it works, and that it has no license yet.

**Architecture:** Edit README.md only. Keep every existing section, command and link. Add a status line, badges, a "How it works" diagram, a "Requirements" list and a "License" section, and reword the one unverified claim.

**Tech Stack:** GitHub-flavoured Markdown, Mermaid (rendered by GitHub), shields.io static badges.

**Spec:** `.kiln/work/20261129-improve-readme-status-line-requirements-how/brief.md` (bounded path: the brief is the design).

## Global Constraints

- Every claim traces to the repo: `src/`, `docs/design.md`, `Cargo.toml`, or the v0.1.0 release.
- No source change. No LICENSE file.
- Badges show only static, true facts: platform `Windows 10 1803+` and Rust `edition 2024`. There is no CI or license to badge.

## Risk flags

- none

## Review Focus

1. **Mermaid rendering.** The diagram must render on GitHub: `<br/>` and `&lt;` inside node labels. Pinned by viewing the README on the PR page.
2. **Anchor links.** `docs/design.md#manual-test-checklist` and `#setup` must still resolve after the new headings. Pinned by a grep of the headings.

---

### Task 1: README front matter, requirements, license

**Files:**
- Modify: `README.md`

**Acceptance:**
- Before `## Setup`, the README has: 2 badges; a one-line audience statement; a **Status: early** line linking the pre-release; `## How it works` with a Mermaid flowchart; `## Requirements`.
- `Ctrl+Z` is no longer stated as verified: "should bring the original text back; this is on the manual checklist and not yet checked".
- The README ends with `## License`: "No license yet. Until one is added, the default copyright applies: you may read the code, but not reuse it."

**Verification:** `grep -n '^## ' README.md` lists How it works, Requirements and License, in order with the existing headings; `cargo test` still passes 34/34 (the README is not compiled, so this is the regression check only).
**Depends on:** none · **Size:** XS

- [ ] **Step 1:** Insert the badges, audience line and status line under `# fixit`. Expected: they appear above the design-notes link.
- [ ] **Step 2:** Insert `## How it works` (Mermaid flowchart: hotkey → terminal? → Ctrl+C → curl.exe/Gemini → Ctrl+V + restore; plus "On any error the selected text stays as it was") and `## Requirements` before `## Setup`.
- [ ] **Step 3:** Reword the `Ctrl+Z` line.
- [ ] **Step 4:** Append `## License`.
- [ ] **Step 5:** Run `grep -n '^## ' README.md`. Expected: How it works, Requirements, Setup, Use, Config, Behaviour and limits, Development, License.
