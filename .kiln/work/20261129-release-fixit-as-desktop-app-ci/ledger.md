# Ledger — 20261129-release-fixit-as-desktop-app-ci

Spec read. Baseline full verify green.
Pre-flight: T1 produces pick_key/registry_key, consumed only inside rewrite.rs; T2 produces assets/fixit.ico used by T3 (.iss SetupIconFile) and T4 (no direct use); T4 consumes the .iss path and Cargo.toml version from T2/T3 — consistent.
Ruling: CI gates are test + build + ISCC + package (Chord's set); clippy, cargo audit and caching skipped — not in spec, would add tools — cost if wrong: lint/audit issues caught later by hand.
Cross-model doubt skipped: non-interactive context. Browser check not run: no browser UI.
Task 1: complete (tests: kiln verify --phase full --task 1/5 → unit exit 0; 40 tests, 6 new pick_key RED→GREEN)
Task 2: complete (tests: kiln verify --phase full --task 2/5 → unit exit 0; icon generated, 7 sizes, previewed at 256 and 16 px; cargo build --locked ok; resource embed itself only on MSVC — verified by CI)
Task 3: Ruling: the key-page confirmation is skipped when WizardSilent — a silent install must not block on a message box; an existing key is kept — cost if wrong: a silent first install leaves fixit without a key, shown by its own "GEMINI_API_KEY is not set" message.
Task 3: complete (grep: one RegWriteStringValue, inside CurStepChanged; no Log calls; .iss compiles only on CI — verified at the PR run)
Task 4: Ruling: github.ref_name reaches the scripts through env (REF_NAME), never interpolated into script text — the CI practice's injection rule — cost if wrong: none.
Task 4: complete (YAML parses, 10 steps; CHANGELOG 0.2.0 section matched by the workflow's regex in Python; CI run itself checked at the PR)
Task 5: Ruling: Install links /releases, not /releases/latest — "latest" skips drafts and pre-releases, so it would 404 until a full release exists — cost if wrong: none.
Task 5: complete (grep: Install replaces Setup; License links LICENSE)
Handover: matrix audit — all 7 pick_key rows covered by key_* tests, which ran green in task 5's verify.
