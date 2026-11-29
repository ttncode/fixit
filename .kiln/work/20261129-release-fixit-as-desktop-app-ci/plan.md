# fixit Desktop Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: use kiln-implement to work this plan task by task. Steps use checkbox (`- [ ]`) syntax, and a checked box is a claim kiln re-checks rather than believes.

**Goal:** Ship fixit 0.2.0 as a CI-built Windows installer that asks for the Gemini key, so install → paste key → done.

**Architecture:** One pure function (`gemini::pick_key`) decides which key to use; `rewrite.rs` feeds it the `HKCU\Environment` value and the process environment on each request. An icon resource is embedded on MSVC builds. An Inno Setup script and a GitHub Actions workflow, both following Chord's, build the installer: on a pull request as an artifact, on a `v*` tag as a draft release.

**Tech Stack:** Rust 2024, `windows` 0.58, `embed-resource` 3 (build-only), Pillow (icon script, run once locally), Inno Setup 6, GitHub Actions on windows-latest.

**Spec:** `.kiln/work/20261129-release-fixit-as-desktop-app-ci/spec.md`

## Global Constraints

- Crates: `toml`, `windows`, and `embed-resource` as a build-dependency only.
- The key lives only in `HKCU\Environment` and in fixit's process. Never in a file, a log, argv or the installer log.
- `Cargo.toml` and the tag are both `0.2.0`. `Cargo.lock` must list every dependency, because CI builds with `--locked`.
- The installer is per-user (`PrivilegesRequired=lowest`) and installs to `{localappdata}\Programs\fixit`.
- The release is a **draft**. The user publishes it.
- Full step: `$HOME/.cargo/bin/cargo test && $HOME/.cargo/bin/cargo check --target x86_64-pc-windows-gnu`.

## Risk flags

- security: the installer collects the API key and writes it to the registry; key trimming and line-break refusal guard curl's stdin header
- public-api: the installer, the release assets and their names are what users download
- ui: installer pages and the app icon

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|---------------|----------------------------|----------------|
| Registry key set | registry `"k1"`, env `"k0"` | `Ok("k1")` | — |
| Only env set | registry `None`, env `"k0"` | `Ok("k0")` | — |
| Whitespace only | registry `"  "`, env `None` | missing | `Err("GEMINI_API_KEY is not set")` |
| Neither | `None`, `None` | — | `Err("GEMINI_API_KEY is not set")` |
| Trailing newline (setx slip) | registry `"k1\r\n"` | `Ok("k1")` | — |
| Inner line break | registry `"k1\nX: y"` | — | `Err("GEMINI_API_KEY contains a line break")` |
| Empty registry falls back | registry `""`, env `"k0"` | `Ok("k0")` | — |

## Review Focus

1. **The key written on Back or Cancel.** A user who types the key then cancels setup expects nothing written. Pinned by writing only in `CurStepChanged(ssPostInstall)` (Task 3), and checked by reading the `.iss`.
2. **CI on a pull request.** `github.ref_name` is `N/merge`, so the tag check must not run there. Pinned by the PR's own CI run (Task 4 verification).
3. **A stale `Cargo.lock`.** `--locked` fails on CI. Pinned by `cargo build --locked` locally after the lockfile update (Task 2).
4. **A GNU build without the resource.** The tray must still get an icon. Pinned by the `IDI_APPLICATION` fallback and `cargo check --target x86_64-pc-windows-gnu` (Task 2).
5. **An upgrade over a running fixit.** Setup must stop it so the exe can be replaced. Pinned by `PrepareToInstall` taskkill (Task 3); the check is the user's, on the draft.

---

### Task 1: Pick the key fresh on each request

**Files:** Modify `src/gemini.rs` (`pick_key` + tests), `src/rewrite.rs` (`ask_gemini`, new `registry_key()`)

**Acceptance:**
- `pick_key` meets every row of the matrix.
- `ask_gemini` uses `pick_key(registry_key(), env::var("GEMINI_API_KEY").ok())`, and the returned trimmed key is what goes into the header.

**Verification:** `cargo test gemini` → all pass; Windows check clean.
**Depends on:** none · **Size:** S

**Interfaces:**
- Produces: `pub fn pick_key(registry: Option<String>, env: Option<String>) -> Result<String, String>`; in rewrite.rs `fn registry_key() -> Option<String>` (`RegGetValueW(HKEY_CURRENT_USER, w!("Environment"), w!("GEMINI_API_KEY"), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, …)`, first call for size, second for data, UTF-16 → String, trailing NULs stripped).

- [ ] **Step 1: Write failing tests** `key_registry_wins`, `key_env_fallback`, `key_blank_is_missing` (the `"  "` and `""` rows), `key_missing`, `key_trimmed`, `key_line_break_refused`, with the matrix's exact values and messages.
- [ ] **Step 2: Run `cargo test gemini`.** Expected: FAIL (not implemented).
- [ ] **Step 3: Implement `pick_key`;** wire it into `ask_gemini`.
- [ ] **Step 4: Run `cargo test` and the Windows check.** Expected: PASS, clean.

### Task 2: Icon

**Files:** Create `assets/make-icon.py`, `assets/fixit.ico`, `assets/fixit.rc`, `build.rs`; Modify `Cargo.toml` (`[build-dependencies] embed-resource = "3"`, `version = "0.2.0"`), `Cargo.lock`, `src/tray.rs` (`icon_data`)

**Acceptance:**
- `python3 assets/make-icon.py` writes `assets/fixit.ico` with 16–256 px images: a dark rounded square and a white check mark.
- `build.rs` embeds it on MSVC only. The tray loads resource 1 and falls back to `IDI_APPLICATION`.
- `Cargo.lock` lists `embed-resource`, and `cargo build --locked` works offline afterwards.

**Verification:** `python3 -c "from PIL import Image; print(Image.open('assets/fixit.ico').info['sizes'])"` prints 7 sizes; `cargo build --locked` (Linux) ok; full step green.
**Depends on:** none · **Size:** M

- [ ] **Step 1:** Write `make-icon.py` from Chord's: same gradient and rounded mask, a check-mark polygon instead of the glyph, and `save(..., sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])`. Run it.
- [ ] **Step 2:** Write `fixit.rc` and `build.rs` (Chord's, renamed), and add the build-dependency and the version bump. Run `cargo build` with network to update the lock, then `cargo build --locked`. Expected: both ok.
- [ ] **Step 3:** In `tray.rs` `icon_data`, load the resource icon with the fallback. Run the full step. Expected: green.

### Task 3: Installer and license

**Files:** Create `installer/fixit.iss`, `LICENSE`

**Acceptance:**
- The `.iss` follows the spec: new AppId, license page, key page with a password field, confirmation in `NextButtonClick`, key write only in `CurStepChanged(ssPostInstall)`, never logged, `ChangesEnvironment=yes`, startup task plus the `[Registry]` Run value with `uninsdeletevalue`, taskkill on upgrade and uninstall, Start menu entry, "Launch fixit now".
- `LICENSE` is MIT, "Copyright (c) 2026 iam-truongtrungnghia".

**Verification:** compiled by ISCC in Task 4's PR run (no Inno Setup here). Locally: `grep -n 'RegWriteStringValue' installer/fixit.iss` shows exactly one call, inside `CurStepChanged`.
**Depends on:** Task 2 (icon path) · **Size:** S

- [ ] **Step 1:** Write `LICENSE`.
- [ ] **Step 2:** Write `fixit.iss` from `chord.iss` with the spec's differences, generating the AppId with `python3 -c "import uuid; print(uuid.uuid4())"`.
- [ ] **Step 3:** Run the grep. Expected: one `RegWriteStringValue`, inside `CurStepChanged`.

### Task 4: CI release workflow and CHANGELOG

**Files:** Create `.github/workflows/release.yml`, `CHANGELOG.md`

**Acceptance:**
- On a pull request: test, build, ISCC, package, then upload `dist/` as an artifact. On a `v*` tag: the same, plus the tag check and `gh release create --draft --verify-tag` with notes from CHANGELOG.
- `CHANGELOG.md` has `## [0.2.0]` and `## [0.1.0]` sections that the notes regex matches.

**Verification:** `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/release.yml'))"` parses; the regex from the workflow, run in Python against CHANGELOG.md, finds the 0.2.0 section; the PR's CI run is green with the artifact (checked at REVIEW/SHIP).
**Depends on:** Tasks 2, 3 · **Size:** S

- [ ] **Step 1:** Write `CHANGELOG.md`.
- [ ] **Step 2:** Write `release.yml` from Chord's with the spec's gating (`if:` on the tag-only and PR-only steps; `VERSION` from Cargo.toml on every event).
- [ ] **Step 3:** Run both local checks. Expected: the YAML parses; the section is found.

### Task 5: README

**Files:** Modify `README.md`

**Acceptance:**
- **Install** replaces Setup steps 1–4: download `fixit-setup-<version>.exe` from Releases, run it, paste the key, done. It includes the SmartScreen note (More info → Run anyway) and the `GEMINI_MODEL` note.
- Building from source moves to Development.
- The status line is updated, and License points to `LICENSE`.

**Verification:** `grep -n '^## ' README.md` shows Install where Setup was; links to `LICENSE` and the releases page exist.
**Depends on:** Tasks 3, 4 · **Size:** XS

- [ ] **Step 1:** Edit the README.
- [ ] **Step 2:** Run the grep. Expected: Install present, Setup gone, License links `LICENSE`.
