# Brief — 20261129-improve-readme-status-line-requirements-how

## What is asked

The user ran `/readme-author generate readme` on 2026-11-21. kiln blocked that edit, because work 20261121-read-docs-design-md-build had passed its review gate. On 2026-11-29 the user said "Go" to doing it as this follow-up work.

- **Who:** visitors to the public repo `ttncode/fixit`, and the user, who will build and run it on Windows.
- **Success:** a reader learns from the README, before reaching Setup, that fixit has not yet run on Windows, what it needs, how it works, and that there is no license yet. Every claim in the README traces to the code or the docs.
- **Out of scope:** any source change; adding a LICENSE file (the user chooses the license); changing docs/design.md.

## What I found

- `README.md` is accurate against the code, as the review of the previous work checked. Its gaps:
  1. Nothing says it is untested on Windows. The v0.1.0 release is marked pre-release for that reason.
  2. The requirements are spread inside Setup: Windows 10 1803+ for `curl.exe` (design.md "Stack"), Rust 1.85+, a Gemini key.
  3. It has no overview of the flow.
  4. `README.md:35` states "`Ctrl+Z` in the app brings the original text back" as fact. It is an open item in the manual checklist (`docs/design.md:132`) and has never been run.
  5. There is no license statement, and `LICENSE*` does not exist.
- There is no CI and no license, so status badges have nothing to point at. Only static facts can be badged: platform and Rust edition.
- Release: https://github.com/ttncode/fixit/releases/tag/v0.1.0 (pre-release).

## Past learnings

none relevant: the project keeps no learnings (`.kiln/learnings/` does not exist).

## Classification

**bounded**: one file, README.md, with an existing structure to edit.
